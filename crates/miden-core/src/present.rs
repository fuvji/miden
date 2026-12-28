//! Frame rate measured from outside: ETW present events.
//!
//! Windows reports every frame a DirectX program shows through the
//! `Microsoft-Windows-DxgKrnl` provider: `Present_Info` (event 184) fires once
//! for each present, with the calling process id in the event header. Current
//! Windows builds do not emit the old `Microsoft-Windows-DXGI` Present_Start
//! and Present_Stop events, so PresentMon reads DxgKrnl too. Miden enables
//! that provider with an event-id filter for 184 only (no other graphics
//! events), counts the events of the Roblox processes, and keeps the busiest
//! process apart from the others. Nothing is injected and nothing is hooked.
//!
//! The trace uses the millisecond flush timer (50 ms), so events reach the
//! overlay at its own 20 Hz pace instead of arriving in one-second bursts.
//! A real-time trace needs administrator rights (Miden.exe requires them), so
//! the frame rate works wherever the overlay is allowed to show.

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

    pub fn take_frames(&self) -> u64 {
        0
    }

    pub fn stop(self) {}
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    const ERROR_SUCCESS: u32 = 0;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const WNODE_FLAG_TRACED_GUID: u32 = 0x0002_0000;
    const EVENT_TRACE_REAL_TIME_MODE: u32 = 0x0000_0100;
    const EVENT_TRACE_CONTROL_STOP: u32 = 1;
    const EVENT_CONTROL_CODE_ENABLE_PROVIDER: u32 = 1;
    const TRACE_LEVEL_INFORMATION: u8 = 4;
    const PROCESS_TRACE_MODE_REAL_TIME: u32 = 0x0000_0100;
    const PROCESS_TRACE_MODE_EVENT_RECORD: u32 = 0x1000_0000;
    const INVALID_HANDLE: u64 = u64::MAX;
    /// `EVENT_TRACE_USE_MS_FLUSH_TIMER` (ntwmi.h): FlushTimer is in milliseconds.
    const EVENT_TRACE_USE_MS_FLUSH_TIMER: u32 = 0x0000_0010;
    /// Flush every 50 ms: each overlay tick gets the frames since the last one.
    const FLUSH_MS: u32 = 50;
    /// `EVENT_ENABLE_PROPERTY_IGNORE_KEYWORD_0` (evntrace.h).
    const EVENT_ENABLE_PROPERTY_IGNORE_KEYWORD_0: u32 = 16;
    /// `EVENT_FILTER_TYPE_EVENT_ID` (evntrace.h).
    const EVENT_FILTER_TYPE_EVENT_ID: u32 = 0x8000_0200;
    /// Microsoft-Windows-DxgKrnl `Present_Info`: one event per app present.
    const PRESENT_EVENT: u16 = 184;
    /// DxgKrnl keywords: Base | Resource | LongHaul | Present.
    const DXGK_KEYWORDS: u64 = 0x0800_0841;
    const DXGK: Guid = Guid { data1: 0x802E_C45A, data2: 0x1E99, data3: 0x4B83, data4: [0x99, 0x20, 0x87, 0xC9, 0x82, 0x77, 0xBA, 0x9D] };
    static SESSIONS: AtomicU64 = AtomicU64::new(0);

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

    /// `EVENT_FILTER_EVENT_ID` for one event id: FilterIn = TRUE.
    #[repr(C)]
    struct EventFilterEventId {
        filter_in: u8,
        reserved: u8,
        count: u16,
        events: [u16; 1],
    }

    /// `ENABLE_TRACE_PARAMETERS` version 2: an event-id filter bound to the
    /// session GUID. Only `Present_Info` reaches the trace, not the thousands
    /// of other DxgKrnl events a busy GPU writes.
    #[repr(C)]
    struct EnableTraceParameters {
        version: u32,
        enable_property: u32,
        control_flags: u32,
        source_id: Guid,
        enable_filter_desc: *mut EventFilterDescriptor,
        filter_desc_count: u32,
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

    #[derive(Default)]
    struct Shared {
        /// Processes whose presents count: every Roblox player process.
        pids: Mutex<Vec<u32>>,
        /// Present counts per process since the last `take_frames`.
        counts: Mutex<Vec<(u32, u64)>>,
    }

    impl Shared {
        /// Count one present of `pid`. Other processes (the desktop, the
        /// recorder, Roblox's crash handler) are ignored here.
        fn count(&self, pid: u32) {
            if self.pids.lock().map(|p| !p.contains(&pid)).unwrap_or(true) {
                return;
            }
            if let Ok(mut counts) = self.counts.lock() {
                if let Some(entry) = counts.iter_mut().find(|(p, _)| *p == pid) {
                    entry.1 += 1;
                } else if counts.len() < 16 {
                    counts.push((pid, 1));
                }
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
                (*props).buffer_size = 64;
                (*props).minimum_buffers = 32;
                (*props).maximum_buffers = 1024;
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

    unsafe extern "system" fn on_event(record: *mut EventRecord) {
        // SAFETY: ETW passes a live record; `user_context` is the `Shared`
        // given to OpenTrace, kept alive until the trace thread has ended.
        let (header, shared) = unsafe {
            let rec = &*record;
            (&rec.event_header, &*rec.user_context.cast::<Shared>())
        };
        if header.event_descriptor.id != PRESENT_EVENT {
            return;
        }
        shared.count(header.process_id);
    }

    /// A running trace of the DxgKrnl present events.
    pub struct PresentWatch {
        shared: Arc<Shared>,
        session: Vec<u16>,
        reader: Option<std::thread::JoinHandle<()>>,
    }

    impl PresentWatch {
        /// Start listening. Fails with a readable reason when Windows refuses
        /// the trace (no administrator rights).
        pub fn start() -> Result<Self, String> {
            let name = wide(&format!("MidenFrames-{}-{}", std::process::id(), SESSIONS.fetch_add(1, Ordering::Relaxed)));
            let mut handle = 0u64;
            let mut props = Properties::new(&name);
            // SAFETY: the name is NUL-terminated and the block is sized for it.
            let mut started = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
            if started == ERROR_ALREADY_EXISTS {
                // A session an earlier run left behind under this name.
                stop_session(&name);
                props = Properties::new(&name);
                // SAFETY: as above.
                started = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
            }
            if started == ERROR_ACCESS_DENIED {
                return Err("Windows needs administrator rights to read the frame rate.".to_owned());
            }
            if started != ERROR_SUCCESS {
                return Err(format!("The frame trace could not start (error {started})."));
            }
            // The event-id filter keeps the trace light: only Present_Info
            // events are delivered, not the rest of the graphics kernel noise.
            let mut filter = EventFilterEventId { filter_in: 1, reserved: 0, count: 1, events: [PRESENT_EVENT] };
            let mut desc = EventFilterDescriptor { ptr: &mut filter as *mut _ as u64, size: std::mem::size_of::<EventFilterEventId>() as u32, kind: EVENT_FILTER_TYPE_EVENT_ID };
            let params = EnableTraceParameters {
                version: 2,
                enable_property: EVENT_ENABLE_PROPERTY_IGNORE_KEYWORD_0,
                control_flags: 0,
                // SAFETY: StartTraceW filled the session GUID in `props`.
                source_id: unsafe { (*props.ptr()).wnode.guid },
                enable_filter_desc: &mut desc,
                filter_desc_count: 1,
            };
            // SAFETY: the handle is the session just started; the provider and
            // parameter blocks live for the call.
            let enabled = unsafe { EnableTraceEx2(handle, &DXGK, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION, DXGK_KEYWORDS, 0, 0, &params as *const _ as *const c_void) };
            if enabled != ERROR_SUCCESS {
                stop_session(&name);
                return Err(format!("The frame trace could not listen for presents (error {enabled})."));
            }

            let shared = Arc::new(Shared::default());
            let for_reader = Arc::clone(&shared);
            let reader_name = name.clone();
            let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
            let reader = std::thread::spawn(move || {
                let mut logfile: EventTraceLogfileW = unsafe { std::mem::zeroed() };
                logfile.logger_name = reader_name.as_ptr().cast_mut();
                logfile.process_trace_mode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
                logfile.event_record_callback = Some(on_event);
                logfile.context = Arc::as_ptr(&for_reader).cast_mut().cast();
                // SAFETY: the logfile block and the name outlive the call;
                // ProcessTrace blocks here until the session is stopped, and
                // `for_reader` outlives it.
                unsafe {
                    let opened = OpenTraceW(&mut logfile);
                    if opened == INVALID_HANDLE {
                        let _ = ready_tx.send(Err("The frame trace could not be opened.".into()));
                        return;
                    }
                    let _ = ready_tx.send(Ok(()));
                    ProcessTrace(&opened, 1, std::ptr::null(), std::ptr::null());
                    CloseTrace(opened);
                }
            });
            match ready_rx.recv() {
                Ok(Ok(())) => Ok(Self { shared, session: name, reader: Some(reader) }),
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
                *guard = pids.to_vec();
            }
        }

        /// Frames of the busiest Roblox process since the last call. Each
        /// Present_Info event is one frame; the busiest process is the game
        /// window, so a second Roblox helper process never inflates it.
        pub fn take_frames(&self) -> u64 {
            let Ok(mut counts) = self.shared.counts.lock() else { return 0 };
            let best = counts.iter().map(|(_, n)| *n).max().unwrap_or(0);
            counts.clear();
            best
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
            assert_eq!(size_of::<EventFilterEventId>(), 6);
            assert_eq!(size_of::<EnableTraceParameters>(), 48);
            assert_eq!(offset_of!(EnableTraceParameters, source_id), 12);
            assert_eq!(offset_of!(EnableTraceParameters, enable_filter_desc), 32);
            assert_eq!(offset_of!(EnableTraceParameters, filter_desc_count), 40);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fps_over, one_percent_low};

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

    #[cfg(windows)]
    #[test]
    fn the_trace_starts_and_stops_or_says_what_it_needs() {
        let started = super::PresentWatch::start();
        match started {
            Ok(watch) => {
                watch.set_pids(&[std::process::id()]);
                std::thread::sleep(std::time::Duration::from_millis(250));
                let _ = watch.take_frames();
                watch.stop();
                // The same name pattern again: a second start works because the first ended.
                super::PresentWatch::start().expect("a second trace").stop();
            }
            Err(why) => assert!(why.contains("administrator"), "{why}"),
        }
    }
}
