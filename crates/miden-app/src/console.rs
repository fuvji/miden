//! Console output for a GUI-subsystem executable: attaches to the parent
//! console when Miden is started with command line flags.

use std::ffi::c_void;
use std::ptr;

#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(dwProcessId: u32) -> i32;
    fn GetStdHandle(nStdHandle: u32) -> *mut c_void;
    fn WriteFile(
        hFile: *mut c_void,
        lpBuffer: *const c_void,
        nNumberOfBytesToWrite: u32,
        lpNumberOfBytesWritten: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> i32;
    fn WriteConsoleW(
        hConsoleOutput: *mut c_void,
        lpBuffer: *const c_void,
        nNumberOfCharsToWrite: u32,
        lpNumberOfCharsWritten: *mut u32,
        lpReserved: *mut c_void,
    ) -> i32;
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *const c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: *mut c_void,
    ) -> *mut c_void;
    fn CloseHandle(hObject: *mut c_void) -> i32;
    fn GetFileType(hFile: *mut c_void) -> u32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Attach to the parent console. Returns true when a console is available.
pub fn attach() -> bool {
    unsafe { AttachConsole(0xFFFF_FFFF) != 0 }
}

fn write_utf8(h: *mut c_void, text: &str) -> bool {
    if h.is_null() || h == -1isize as *mut c_void {
        return false;
    }
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(b'\r');
    bytes.push(b'\n');
    let mut written = 0u32;
    unsafe {
        WriteFile(
            h,
            bytes.as_ptr() as *const c_void,
            bytes.len() as u32,
            &mut written,
            ptr::null_mut(),
        ) != 0
    }
}

/// Print one line to the attached console, or to redirected stdout.
pub fn line(text: &str) {
    unsafe {
        // Redirected stdout (a file or a pipe) takes the text first, so
        // `Miden --status > file` and pipes capture it.
        let stdout = GetStdHandle(0xFFFF_FFF5);
        let kind = GetFileType(stdout);
        if (kind == 1 /* FILE_TYPE_DISK */ || kind == 3/* FILE_TYPE_PIPE */)
            && write_utf8(stdout, text)
        {
            return;
        }
        // A real console handle accepts UTF-16 directly.
        let name = wide("CONOUT$");
        let con = CreateFileW(
            name.as_ptr(),
            0x4000_0000,
            3,
            ptr::null(),
            3,
            0,
            ptr::null_mut(),
        );
        if con != -1isize as *mut c_void && !con.is_null() {
            let mut units: Vec<u16> = text.encode_utf16().collect();
            units.push(b'\r' as u16);
            units.push(b'\n' as u16);
            let mut written = 0u32;
            let ok = WriteConsoleW(
                con,
                units.as_ptr() as *const c_void,
                units.len() as u32,
                &mut written,
                ptr::null_mut(),
            );
            CloseHandle(con);
            if ok != 0 {
                return;
            }
        }
        // A console that is not CONOUT$ (rare): plain inherited handle.
        let stdout = GetStdHandle(0xFFFF_FFF5);
        if !write_utf8(stdout, text) {
            // Last resort: write to CONOUT$ as UTF-8.
            let con = CreateFileW(
                name.as_ptr(),
                0x4000_0000,
                3,
                ptr::null(),
                3,
                0,
                ptr::null_mut(),
            );
            if con != -1isize as *mut c_void && !con.is_null() {
                write_utf8(con, text);
                CloseHandle(con);
            }
        }
    }
}
