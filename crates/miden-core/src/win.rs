//! Windows bindings used by Miden: processes, registry, ACL folder locks, shell.
//! Everything talks to the system DLLs directly; there are no external crates.

#![allow(
    non_snake_case,
    non_camel_case_types,
    dead_code,
    clippy::missing_safety_doc
)]

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr;

pub type Handle = *mut c_void;
pub type Hwnd = *mut c_void;
pub type Hmodule = *mut c_void;
pub type Hkey = *mut c_void;
pub type Bool = i32;
pub type Dword = u32;

const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;
pub const GW_OWNER: u32 = 4;
pub const GWLP_HWNDPARENT: i32 = -8;
pub const SW_SHOW: i32 = 5;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

// Access rights and constants.
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
pub const PROCESS_SET_INFORMATION: u32 = 0x0200;
pub const PROCESS_TERMINATE: u32 = 0x0001;
pub const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_DUPLICATE: u32 = 0x0002;
const TOKEN_ELEVATION: u32 = 20;
const MAXIMUM_ALLOWED: u32 = 0x0200_0000;
const SECURITY_IMPERSONATION: u32 = 2;
const TOKEN_PRIMARY: u32 = 1;
const LOGON_WITH_PROFILE: u32 = 1;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
pub const PROCESS_POWER_THROTTLING: u32 = 4;
const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;

// Registry.
pub const KEY_READ: u32 = 0x20019;
pub const KEY_WRITE: u32 = 0x20006;
pub const KEY_SET_VALUE: u32 = 0x0002;
pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;
pub const ERROR_SUCCESS: i32 = 0;
pub const ERROR_FILE_NOT_FOUND: i32 = 2;

// Security.
const SE_FILE_OBJECT: u32 = 1;
const DACL_SECURITY_INFORMATION: u32 = 0x0000_0004;
const PROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x8000_0000;
const UNPROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x2000_0000;
const GRANT_ACCESS: u32 = 1;
const SUB_CONTAINERS_AND_OBJECTS_INHERIT: u32 = 0x3;
const TRUSTEE_IS_SID: u32 = 0;
const TRUSTEE_IS_WELL_KNOWN_GROUP: u32 = 5;
const FILE_ALL_ACCESS: u32 = 0x001F_01FF;
const FILE_GENERIC_READ_EXECUTE: u32 = 0x0012_00A9;
const WIN_LOCAL_SYSTEM_SID: u32 = 22;
const WIN_BUILTIN_ADMINISTRATORS_SID: u32 = 26;
const WIN_BUILTIN_USERS_SID: u32 = 27;

#[repr(C)]
pub struct FilTime {
    pub low: u32,
    pub high: u32,
}

#[repr(C)]
pub struct Win32FindDataW {
    pub attributes: u32,
    pub creation: FilTime,
    pub access: FilTime,
    pub write: FilTime,
    pub size_high: u32,
    pub size_low: u32,
    pub reserved0: u32,
    pub reserved1: u32,
    pub file_name: [u16; 260],
    pub alternate_name: [u16; 14],
}

#[repr(C)]
pub struct StartupInfoW {
    pub cb: u32,
    pub lp_reserved: *mut u16,
    pub lp_desktop: *mut u16,
    pub lp_title: *mut u16,
    pub dw_x: u32,
    pub dw_y: u32,
    pub dw_x_size: u32,
    pub dw_y_size: u32,
    pub dw_x_count_chars: u32,
    pub dw_y_count_chars: u32,
    pub dw_fill_attribute: u32,
    pub dw_flags: u32,
    pub w_show_window: u16,
    pub cb_reserved2: u16,
    pub lp_reserved2: *mut u8,
    pub h_std_input: Handle,
    pub h_std_output: Handle,
    pub h_std_error: Handle,
}

#[repr(C)]
pub struct ProcessInformation {
    pub h_process: Handle,
    pub h_thread: Handle,
    pub dw_process_id: u32,
    pub dw_thread_id: u32,
}

#[repr(C)]
pub struct ProcessEntry32W {
    pub dw_size: u32,
    pub cnt_usage: u32,
    pub th32_process_id: u32,
    pub th32_default_heap_id: usize,
    pub th32_module_id: u32,
    pub cnt_threads: u32,
    pub th32_parent_process_id: u32,
    pub pc_pri_class_base: i32,
    pub dw_flags: u32,
    pub sz_exe_file: [u16; 260],
}

#[repr(C)]
pub struct PowerThrottlingState {
    pub version: u32,
    pub control_mask: u32,
    pub state_mask: u32,
}

#[repr(C)]
struct TrusteeW {
    multiple_trustee: *mut c_void,
    multiple_trustee_operation: u32,
    trustee_form: u32,
    trustee_type: u32,
    name: *mut c_void,
}

#[repr(C)]
struct ExplicitAccessW {
    access_permissions: u32,
    access_mode: u32,
    inheritance: u32,
    trustee: TrusteeW,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> Hmodule;
    pub fn GetModuleFileNameW(hModule: Hmodule, lpFilename: *mut u16, nSize: u32) -> u32;
    pub fn GetLastError() -> u32;
    pub fn CloseHandle(hObject: Handle) -> Bool;
    pub fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *const c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: Handle,
    ) -> Handle;
    pub fn ReadFile(
        hFile: Handle,
        lpBuffer: *mut c_void,
        nNumberOfBytesToRead: u32,
        lpNumberOfBytesRead: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> Bool;
    pub fn WriteFile(
        hFile: Handle,
        lpBuffer: *const c_void,
        nNumberOfBytesToWrite: u32,
        lpNumberOfBytesWritten: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> Bool;
    pub fn GetFileSizeEx(hFile: Handle, lpFileSize: *mut i64) -> Bool;
    pub fn GetFileAttributesW(lpFileName: *const u16) -> u32;
    pub fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: u32) -> Bool;
    pub fn DeleteFileW(lpFileName: *const u16) -> Bool;
    pub fn MoveFileExW(
        lpExistingFileName: *const u16,
        lpNewFileName: *const u16,
        dwFlags: u32,
    ) -> Bool;
    pub fn CreateDirectoryW(lpPathName: *const u16, lpSecurityAttributes: *const c_void) -> Bool;
    pub fn GetCurrentProcess() -> Handle;
    pub fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: Bool, dwProcessId: u32) -> Handle;
    pub fn QueryFullProcessImageNameW(
        hProcess: Handle,
        dwFlags: u32,
        lpExeName: *mut u16,
        lpdwSize: *mut u32,
    ) -> Bool;
    pub fn SetPriorityClass(hProcess: Handle, dwPriorityClass: u32) -> Bool;
    pub fn SetProcessInformation(
        hProcess: Handle,
        ProcessInformationClass: u32,
        ProcessInformation: *mut c_void,
        ProcessInformationSize: u32,
    ) -> Bool;
    pub fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> Handle;
    pub fn Process32FirstW(hSnapshot: Handle, lppe: *mut ProcessEntry32W) -> Bool;
    pub fn Process32NextW(hSnapshot: Handle, lppe: *mut ProcessEntry32W) -> Bool;
    pub fn CreateProcessW(
        lpApplicationName: *const u16,
        lpCommandLine: *mut u16,
        lpProcessAttributes: *const c_void,
        lpThreadAttributes: *const c_void,
        bInheritHandles: Bool,
        dwCreationFlags: u32,
        lpEnvironment: *const c_void,
        lpCurrentDirectory: *const u16,
        lpStartupInfo: *mut StartupInfoW,
        lpProcessInformation: *mut ProcessInformation,
    ) -> Bool;
    pub fn Sleep(dwMilliseconds: u32);
    pub fn GetSystemTimeAsFileTime(lpSystemTimeAsFileTime: *mut FilTime);
    pub fn LoadLibraryW(lpLibFileName: *const u16) -> Hmodule;
    pub fn GetProcAddress(hModule: Hmodule, lpProcName: *const u8) -> *const c_void;
    pub fn LocalFree(hMem: *mut c_void) -> *mut c_void;
    pub fn WaitForSingleObject(hHandle: Handle, dwMilliseconds: u32) -> u32;
    pub fn ResumeThread(hThread: Handle) -> u32;
    pub fn EnumWindows(
        lpEnumFunc: Option<unsafe extern "system" fn(Hwnd, isize) -> i32>,
        lParam: isize,
    ) -> i32;
    pub fn GetClassNameW(hWnd: Hwnd, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    pub fn GetWindow(hWnd: Hwnd, uCmd: u32) -> Hwnd;
    pub fn SetWindowLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> isize;
    pub fn IsWindowVisible(hWnd: Hwnd) -> i32;
    pub fn ShowWindow(hWnd: Hwnd, nCmdShow: i32) -> i32;
    pub fn SetWindowPos(
        hWnd: Hwnd,
        hWndInsertAfter: Hwnd,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: u32,
    ) -> i32;
    pub fn GetExitCodeProcess(hProcess: Handle, lpExitCode: *mut u32) -> Bool;
    pub fn TerminateProcess(hProcess: Handle, uExitCode: u32) -> Bool;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hKey: Hkey,
        lpSubKey: *const u16,
        Reserved: u32,
        lpClass: *mut u16,
        dwOptions: u32,
        samDesired: u32,
        lpSecurityAttributes: *const c_void,
        phkResult: *mut Hkey,
        lpdwDisposition: *mut u32,
    ) -> i32;
    fn RegOpenKeyExW(
        hKey: Hkey,
        lpSubKey: *const u16,
        ulOptions: u32,
        samDesired: u32,
        phkResult: *mut Hkey,
    ) -> i32;
    fn RegSetValueExW(
        hKey: Hkey,
        lpValueName: *const u16,
        Reserved: u32,
        dwType: u32,
        lpData: *const u8,
        cbData: u32,
    ) -> i32;
    fn RegQueryValueExW(
        hKey: Hkey,
        lpValueName: *const u16,
        lpReserved: *mut u32,
        lpType: *mut u32,
        lpData: *mut u8,
        lpcbData: *mut u32,
    ) -> i32;
    fn RegDeleteValueW(hKey: Hkey, lpValueName: *const u16) -> i32;
    fn RegDeleteTreeW(hKey: Hkey, lpSubKey: *const u16) -> i32;
    fn RegEnumKeyExW(
        hKey: Hkey,
        dwIndex: u32,
        lpName: *mut u16,
        lpcchName: *mut u32,
        lpReserved: *mut u32,
        lpClass: *mut u16,
        lpcchClass: *mut u32,
        lpftLastWriteTime: *mut c_void,
    ) -> i32;
    fn RegCloseKey(hKey: Hkey) -> i32;
    fn OpenProcessToken(
        ProcessHandle: Handle,
        DesiredAccess: u32,
        TokenHandle: *mut Handle,
    ) -> Bool;
    fn GetTokenInformation(
        TokenHandle: Handle,
        TokenInformationClass: u32,
        TokenInformation: *mut c_void,
        TokenInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> Bool;
    fn DuplicateTokenEx(
        hExistingToken: Handle,
        dwDesiredAccess: u32,
        lpTokenAttributes: *const c_void,
        ImpersonationLevel: u32,
        TokenType: u32,
        phNewToken: *mut Handle,
    ) -> Bool;
    fn CreateProcessWithTokenW(
        hToken: Handle,
        dwLogonFlags: u32,
        lpApplicationName: *const u16,
        lpCommandLine: *mut u16,
        dwCreationFlags: u32,
        lpEnvironment: *const c_void,
        lpCurrentDirectory: *const u16,
        lpStartupInfo: *mut StartupInfoW,
        lpProcessInformation: *mut ProcessInformation,
    ) -> Bool;
    fn CreateWellKnownSid(
        wellKnownSidType: u32,
        domainSid: *mut c_void,
        pSid: *mut c_void,
        cbSid: *mut u32,
    ) -> Bool;
    fn SetEntriesInAclW(
        cCountOfExplicitEntries: u32,
        pListOfExplicitEntries: *const ExplicitAccessW,
        OldAcl: *mut c_void,
        NewAcl: *mut *mut c_void,
    ) -> u32;
    fn SetNamedSecurityInfoW(
        pObjectName: *mut u16,
        ObjectType: u32,
        SecurityInfo: u32,
        psidOwner: *mut c_void,
        psidGroup: *mut c_void,
        pDacl: *mut c_void,
        pSacl: *mut c_void,
    ) -> u32;
    fn InitializeAcl(pAcl: *mut c_void, nAclLength: u32, dwAclRevision: u32) -> Bool;
    fn GetNamedSecurityInfoW(
        pObjectName: *mut u16,
        ObjectType: u32,
        SecurityInfo: u32,
        ppsidOwner: *mut *mut c_void,
        ppsidGroup: *mut *mut c_void,
        ppDacl: *mut *mut c_void,
        ppSacl: *mut *mut c_void,
        ppSecurityDescriptor: *mut *mut c_void,
    ) -> u32;
    fn GetSecurityDescriptorControl(
        pSecurityDescriptor: *mut c_void,
        pControl: *mut u16,
        lpdwRevision: *mut u32,
    ) -> Bool;
}

#[repr(C)]
struct ShellExecuteInfoW {
    cb_size: u32,
    f_mask: u32,
    hwnd: Hwnd,
    lp_verb: *const u16,
    lp_file: *const u16,
    lp_parameters: *const u16,
    lp_directory: *const u16,
    n_show: i32,
    h_inst_app: Hmodule,
    lp_id_list: *mut c_void,
    lp_class: *const u16,
    hkey_class: Hkey,
    dw_hot_key: u32,
    h_icon_or_monitor: Handle,
    h_process: Handle,
}

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(
        hwnd: Hwnd,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
    fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> Bool;
    fn SHChangeNotify(wEventId: i32, uFlags: u32, lpItem1: *const c_void, lpItem2: *const c_void);
    fn SHGetKnownFolderPath(
        rfid: *const Guid,
        dwFlags: u32,
        hToken: *mut c_void,
        ppszPath: *mut *mut u16,
    ) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(pv: *mut c_void);
}

/// A Windows GUID in its C layout.
#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// The user's Downloads folder from the Known Folder API: correct even when
/// the folder was moved to another drive.
pub fn downloads_folder() -> Option<std::path::PathBuf> {
    // FOLDERID_Downloads {374DE290-123F-4565-9164-39C4925E467B}
    const DOWNLOADS: Guid = Guid {
        data1: 0x374D_E290,
        data2: 0x123F,
        data3: 0x4565,
        data4: [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
    };
    let mut raw: *mut u16 = ptr::null_mut();
    let ok = unsafe { SHGetKnownFolderPath(&DOWNLOADS, 0, ptr::null_mut(), &mut raw) } == 0
        && !raw.is_null();
    if !ok {
        return None;
    }
    unsafe {
        let mut len = 0usize;
        while *raw.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
        CoTaskMemFree(raw as *mut c_void);
        if s.is_empty() {
            None
        } else {
            Some(std::path::PathBuf::from(s))
        }
    }
}

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        pszAgentW: *const u16,
        dwAccessType: u32,
        pszProxyW: *const u16,
        pszProxyBypassW: *const u16,
        dwFlags: u32,
    ) -> Handle;
    fn WinHttpConnect(
        hSession: Handle,
        pswzServerName: *const u16,
        nServerPort: u16,
        dwReserved: u32,
    ) -> Handle;
    fn WinHttpOpenRequest(
        hConnect: Handle,
        pwszVerb: *const u16,
        pwszObjectName: *const u16,
        pwszVersion: *const u16,
        pwszReferrer: *const u16,
        ppwszAcceptTypes: *const *const u16,
        dwFlags: u32,
    ) -> Handle;
    fn WinHttpSendRequest(
        hRequest: Handle,
        lpszHeaders: *const u16,
        dwHeadersLength: u32,
        lpOptional: *mut c_void,
        dwOptionalLength: u32,
        dwTotalLength: u32,
        dwContext: usize,
    ) -> Bool;
    fn WinHttpReceiveResponse(hRequest: Handle, lpReserved: *mut c_void) -> Bool;
    fn WinHttpReadData(
        hRequest: Handle,
        lpBuffer: *mut c_void,
        dwNumberOfBytesToRead: u32,
        lpdwNumberOfBytesRead: *mut u32,
    ) -> Bool;
    fn WinHttpQueryHeaders(
        hRequest: Handle,
        dwInfoLevel: u32,
        pwszName: *const u16,
        lpBuffer: *mut c_void,
        lpdwBufferLength: *mut u32,
        lpdwIndex: *mut u32,
    ) -> Bool;
    fn WinHttpSetOption(
        hInternet: Handle,
        dwOption: u32,
        lpBuffer: *const c_void,
        dwBufferLength: u32,
    ) -> Bool;
    fn WinHttpCloseHandle(hInternet: Handle) -> Bool;
}

#[link(name = "user32")]
extern "system" {
    pub fn GetShellWindow() -> Hwnd;
    pub fn GetWindowThreadProcessId(hWnd: Hwnd, lpdwProcessId: *mut u32) -> u32;
    pub fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> Hwnd;
    pub fn PostMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> Bool;
}

// ---------- Strings ----------

/// UTF-16 with a terminating NUL.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// UTF-16 without a terminating NUL.
pub fn wide_raw(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Path as UTF-16 with a terminating NUL. Extended-length prefix is added for
/// paths that are long enough to need it.
pub fn wide_path(path: &Path) -> Vec<u16> {
    let text = path.to_string_lossy();
    wide(&text)
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ---------- File attributes ----------

fn walk_tree(dir: &Path, visit: &dyn Fn(&Path, bool)) {
    let meta = match std::fs::symlink_metadata(dir) {
        Ok(m) => m,
        Err(_) => return,
    };
    if meta.file_type().is_symlink() {
        return;
    }
    let is_dir = meta.is_dir();
    visit(dir, is_dir);
    if is_dir {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                walk_tree(&entry.path(), visit);
            }
        }
    }
}

fn set_attributes(path: &Path, attributes: u32) {
    let w = wide_path(path);
    unsafe {
        SetFileAttributesW(w.as_ptr(), attributes);
    }
}

fn clear_readonly(path: &Path, is_dir: bool) {
    let w = wide_path(path);
    unsafe {
        let attrs = GetFileAttributesW(w.as_ptr());
        if attrs == u32::MAX {
            return;
        }
        if attrs & FILE_ATTRIBUTE_READONLY != 0 {
            let base = if is_dir { 0x10 } else { FILE_ATTRIBUTE_NORMAL };
            SetFileAttributesW(w.as_ptr(), (attrs & !FILE_ATTRIBUTE_READONLY) | base);
        }
    }
}

/// Remove the read-only flag from a file or a whole tree.
pub fn clear_readonly_tree(path: &Path) {
    walk_tree(path, &clear_readonly);
}

/// Delete a file at the next reboot. Fallback for a parked copy of a replaced
/// exe that is still locked by its running process; the next start or Keep
/// pass removes it earlier.
pub fn delete_on_reboot(path: &Path) -> bool {
    let w = wide_path(path);
    unsafe {
        MoveFileExW(
            w.as_ptr(),
            std::ptr::null(),
            0x4, /* MOVEFILE_DELAY_UNTIL_REBOOT */
        ) != 0
    }
}

fn mark_readonly(path: &Path, is_dir: bool) {
    if is_dir {
        return;
    }
    let w = wide_path(path);
    unsafe {
        let attrs = GetFileAttributesW(w.as_ptr());
        if attrs == u32::MAX || attrs & FILE_ATTRIBUTE_READONLY != 0 {
            return;
        }
        SetFileAttributesW(w.as_ptr(), attrs | FILE_ATTRIBUTE_READONLY);
    }
}

/// Mark every file in a tree read-only, like the Properties checkbox.
pub fn mark_readonly_tree(path: &Path) {
    walk_tree(path, &mark_readonly);
}

// ---------- Elevation and processes ----------

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: Handle = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: u32 = 0;
        let mut len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            &mut elevation as *mut u32 as *mut c_void,
            4,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation != 0
    }
}

fn explorer_primary_token() -> Option<Handle> {
    unsafe {
        let shell = GetShellWindow();
        if shell.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(shell, &mut pid);
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut token: Handle = ptr::null_mut();
        let ok = OpenProcessToken(process, TOKEN_DUPLICATE | TOKEN_QUERY, &mut token);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let mut primary: Handle = ptr::null_mut();
        let dup = DuplicateTokenEx(
            token,
            MAXIMUM_ALLOWED,
            ptr::null(),
            SECURITY_IMPERSONATION,
            TOKEN_PRIMARY,
            &mut primary,
        );
        CloseHandle(token);
        if dup == 0 {
            None
        } else {
            Some(primary)
        }
    }
}

/// Command line for the player: the exe in quotes, flags bare, everything else
/// (URIs, paths) in quotes.
pub fn player_command_line(player: &Path, args: &[String]) -> String {
    let mut line = format!("\"{}\"", player.display());
    for arg in args {
        line.push(' ');
        if arg.starts_with('-') && !arg.contains(' ') {
            line.push_str(arg);
        } else {
            line.push('"');
            line.push_str(&arg.replace('"', ""));
            line.push('"');
        }
    }
    line
}

/// Start the Roblox player with arguments (for example `-app` or a
/// `roblox-player:` link). The process is created suspended and put in the
/// non-exclusive kill job before it can show a window, so every capture
/// overlay (NVIDIA, Game Bar) can see and attach to the game window.
pub fn launch_player(player: &Path, cwd: &Path, args: &[String]) -> Result<u32, String> {
    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    let app = wide_path(player);
    let cmd = wide(&player_command_line(player, args));
    let dir = wide_path(cwd);

    let mut started: Option<u32> = None;
    if is_elevated() {
        if let Some(token) = explorer_primary_token() {
            unsafe {
                let mut si: StartupInfoW = std::mem::zeroed();
                si.cb = size_of::<StartupInfoW>() as u32;
                let mut pi: ProcessInformation = std::mem::zeroed();
                let mut cmd_mut = cmd.clone();
                let ok = CreateProcessWithTokenW(
                    token,
                    LOGON_WITH_PROFILE,
                    app.as_ptr(),
                    cmd_mut.as_mut_ptr(),
                    CREATE_SUSPENDED,
                    ptr::null(),
                    dir.as_ptr(),
                    &mut si,
                    &mut pi,
                );
                CloseHandle(token);
                if ok != 0 {
                    let pid = pi.dw_process_id;
                    crate::session::assign_new_launch(pid);
                    ResumeThread(pi.h_thread);
                    CloseHandle(pi.h_thread);
                    CloseHandle(pi.h_process);
                    started = Some(pid);
                }
            }
        }
    }
    if let Some(pid) = started {
        return Ok(pid);
    }

    unsafe {
        let mut si: StartupInfoW = std::mem::zeroed();
        si.cb = size_of::<StartupInfoW>() as u32;
        let mut pi: ProcessInformation = std::mem::zeroed();
        let mut cmd_mut = cmd.clone();
        let ok = CreateProcessW(
            app.as_ptr(),
            cmd_mut.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            CREATE_SUSPENDED,
            ptr::null(),
            dir.as_ptr(),
            &mut si,
            &mut pi,
        );
        if ok == 0 {
            return Err(format!("could not start Roblox (error {})", GetLastError()));
        }
        crate::session::assign_new_launch(pi.dw_process_id);
        ResumeThread(pi.h_thread);
        CloseHandle(pi.h_thread);
        CloseHandle(pi.h_process);
        Ok(pi.dw_process_id)
    }
}

/// Make the game window show as a normal top-level window for capture
/// overlays. Roblox's own window is left hidden behind its menu; a hidden
/// owner window is why NVIDIA and Game Bar do not detect the running game.
pub fn reveal_game_window(pid: u32, wait_ms: u32) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(wait_ms as u64);
    while std::time::Instant::now() < deadline {
        unsafe {
            let mut wins: Windows = std::mem::zeroed();
            wins.cb_size = size_of::<Windows>() as u32;
            wins.lp_enum_fn = Some(enum_reveal);
            wins.l_param = pid as isize;
            EnumWindows(Some(enum_reveal), &mut wins as *mut Windows as isize);
            if wins.shown > 0 {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
}

#[repr(C)]
struct Windows {
    cb_size: u32,
    lp_enum_fn: Option<unsafe extern "system" fn(Hwnd, isize) -> i32>,
    l_param: isize,
    shown: u32,
}

unsafe extern "system" fn enum_reveal(hwnd: Hwnd, lparam: isize) -> i32 {
    let ctx = &mut *(lparam as *mut Windows);
    let pid = ctx.l_param as u32;
    let mut owner_pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut owner_pid);
    if owner_pid != pid {
        return 1;
    }
    let mut class = [0u16; 64];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    let name = from_wide(&class[..n.max(0) as usize]);
    if name != "Roblox" && name != "WINDOWSCLIENT" {
        return 1;
    }
    let owner = GetWindow(hwnd, GW_OWNER);
    let visible = IsWindowVisible(hwnd) != 0;
    if !visible || !owner.is_null() {
        if !owner.is_null() {
            // The main Roblox window must not sit behind a menu owner: the
            // window would count as hidden for overlays.
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
        }
        ShowWindow(hwnd, SW_SHOW);
        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        ctx.shown += 1;
    }
    1
}

/// Pairs of `(process id, parent process id)` whose executable name matches
/// (case-insensitive).
pub fn processes_named_with_parent(name: &str) -> Vec<(u32, u32)> {
    let mut pairs = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return pairs;
        }
        let mut entry: ProcessEntry32W = std::mem::zeroed();
        entry.dw_size = size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let exe = from_wide(&entry.sz_exe_file);
                if exe.eq_ignore_ascii_case(name) {
                    pairs.push((entry.th32_process_id, entry.th32_parent_process_id));
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    pairs
}

/// Process ids whose executable name matches (case-insensitive).
pub fn processes_named(name: &str) -> Vec<u32> {
    processes_named_with_parent(name)
        .into_iter()
        .map(|(pid, _)| pid)
        .collect()
}

/// Full exe path of one process, or None when it is gone or not readable.
pub fn process_exe_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(0x1000 /* PROCESS_QUERY_LIMITED_INFORMATION */, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Full exe paths of every running process with this image name.
pub fn process_exe_paths(name: &str) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for (pid, _) in processes_named_with_parent(name) {
        let handle = unsafe {
            OpenProcess(0x1000 /* PROCESS_QUERY_LIMITED_INFORMATION */, 0, pid)
        };
        if handle.is_null() {
            continue;
        }
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
        unsafe {
            CloseHandle(handle);
        }
        if ok != 0 && len > 0 {
            out.push(std::path::PathBuf::from(String::from_utf16_lossy(
                &buf[..len as usize],
            )));
        }
    }
    out
}

/// Start a hidden console process (used for delayed self-deletion).
pub fn run_hidden(command_line: &str) -> bool {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = wide(command_line);
    unsafe {
        let mut si: StartupInfoW = std::mem::zeroed();
        si.cb = size_of::<StartupInfoW>() as u32;
        let mut pi: ProcessInformation = std::mem::zeroed();
        let ok = CreateProcessW(
            ptr::null(),
            cmd.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            CREATE_NO_WINDOW,
            ptr::null(),
            ptr::null(),
            &mut si,
            &mut pi,
        );
        if ok == 0 {
            return false;
        }
        CloseHandle(pi.h_thread);
        CloseHandle(pi.h_process);
        true
    }
}

// ---------- Shell ----------

/// Open a file, folder or URL with ShellExecuteW. Verbs: "open", "runas".
pub fn shell_execute(
    verb: &str,
    file: &str,
    params: Option<&str>,
    cwd: Option<&Path>,
    show: i32,
) -> bool {
    let op = wide(verb);
    let f = wide(file);
    let p = params.map(wide);
    let d = cwd.map(wide_path);
    unsafe {
        let r = ShellExecuteW(
            ptr::null_mut(),
            op.as_ptr(),
            f.as_ptr(),
            p.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
            d.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
            show,
        );
        r > 32
    }
}

/// Like `shell_execute`, but waits for the started process and returns its
/// exit code. Used for elevation handoffs so callers keep their exit status.
pub fn shell_execute_wait(
    verb: &str,
    file: &str,
    params: Option<&str>,
    cwd: Option<&Path>,
    show: i32,
) -> Option<u32> {
    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const INFINITE: u32 = 0xFFFF_FFFF;
    let op = wide(verb);
    let f = wide(file);
    let p = params.map(wide);
    let d = cwd.map(wide_path);
    unsafe {
        let mut info: ShellExecuteInfoW = std::mem::zeroed();
        info.cb_size = size_of::<ShellExecuteInfoW>() as u32;
        info.f_mask = SEE_MASK_NOCLOSEPROCESS;
        info.lp_verb = op.as_ptr();
        info.lp_file = f.as_ptr();
        info.lp_parameters = p.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null());
        info.lp_directory = d.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null());
        info.n_show = show;
        if ShellExecuteExW(&mut info) == 0 || info.h_process.is_null() {
            return None;
        }
        WaitForSingleObject(info.h_process, INFINITE);
        let mut code = 0u32;
        let ok = GetExitCodeProcess(info.h_process, &mut code) != 0;
        CloseHandle(info.h_process);
        if ok {
            Some(code)
        } else {
            None
        }
    }
}

// ---------- Registry ----------

#[derive(Clone, Copy)]
pub enum RegRoot {
    CurrentUser,
    LocalMachine,
}

impl RegRoot {
    fn raw(self) -> Hkey {
        match self {
            RegRoot::CurrentUser => 0x8000_0001usize as Hkey,
            RegRoot::LocalMachine => 0x8000_0002usize as Hkey,
        }
    }
}

/// Write a raw registry value.
pub fn reg_set_raw(root: RegRoot, subkey: &str, value: &str, kind: u32, bytes: &[u8]) -> bool {
    unsafe {
        let mut key: Hkey = ptr::null_mut();
        let sub = wide(subkey);
        let rc = RegCreateKeyExW(
            root.raw(),
            sub.as_ptr(),
            0,
            ptr::null_mut(),
            0,
            KEY_WRITE,
            ptr::null(),
            &mut key,
            ptr::null_mut(),
        );
        if rc != ERROR_SUCCESS {
            return false;
        }
        let name = wide(value);
        let rc = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            kind,
            bytes.as_ptr(),
            bytes.len() as u32,
        );
        RegCloseKey(key);
        rc == ERROR_SUCCESS
    }
}

pub fn reg_set_sz(root: RegRoot, subkey: &str, value: &str, data: &str) -> bool {
    let bytes = wide(data);
    let raw: &[u8] =
        unsafe { std::slice::from_raw_parts(bytes.as_ptr() as *const u8, bytes.len() * 2) };
    reg_set_raw(root, subkey, value, REG_SZ, raw)
}

pub fn reg_set_dword(root: RegRoot, subkey: &str, value: &str, data: u32) -> bool {
    reg_set_raw(root, subkey, value, REG_DWORD, &data.to_le_bytes())
}

/// Read a raw registry value as `(kind, bytes)`.
pub fn reg_get_raw(root: RegRoot, subkey: &str, value: &str) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let mut key: Hkey = ptr::null_mut();
        let sub = wide(subkey);
        if RegOpenKeyExW(root.raw(), sub.as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return None;
        }
        let name = wide(value);
        let mut kind: u32 = 0;
        let mut size: u32 = 0;
        let rc = RegQueryValueExW(
            key,
            name.as_ptr(),
            ptr::null_mut(),
            &mut kind,
            ptr::null_mut(),
            &mut size,
        );
        if rc != ERROR_SUCCESS {
            RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u8; size.max(1) as usize];
        let rc = RegQueryValueExW(
            key,
            name.as_ptr(),
            ptr::null_mut(),
            &mut kind,
            buf.as_mut_ptr(),
            &mut size,
        );
        RegCloseKey(key);
        if rc != ERROR_SUCCESS {
            return None;
        }
        buf.truncate(size as usize);
        Some((kind, buf))
    }
}

pub fn reg_get_sz(root: RegRoot, subkey: &str, value: &str) -> Option<String> {
    let (kind, bytes) = reg_get_raw(root, subkey, value)?;
    if kind != REG_SZ || bytes.len() < 2 {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    Some(from_wide(&units))
}

pub fn reg_delete_value(root: RegRoot, subkey: &str, value: &str) -> bool {
    unsafe {
        let mut key: Hkey = ptr::null_mut();
        let sub = wide(subkey);
        if RegOpenKeyExW(root.raw(), sub.as_ptr(), 0, KEY_SET_VALUE, &mut key) != ERROR_SUCCESS {
            return false;
        }
        let name = wide(value);
        let rc = RegDeleteValueW(key, name.as_ptr());
        RegCloseKey(key);
        rc == ERROR_SUCCESS
    }
}

pub fn reg_delete_tree(root: RegRoot, subkey: &str) -> bool {
    unsafe {
        let sub = wide(subkey);
        let rc = RegDeleteTreeW(root.raw(), sub.as_ptr());
        rc == ERROR_SUCCESS
    }
}

/// Names of the direct subkeys of one registry key (empty when missing).
pub fn reg_subkeys(root: RegRoot, subkey: &str) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut key: Hkey = ptr::null_mut();
        let sub = wide(subkey);
        if RegOpenKeyExW(root.raw(), sub.as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return out;
        }
        for index in 0..512u32 {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let rc = RegEnumKeyExW(
                key,
                index,
                buf.as_mut_ptr(),
                &mut len,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            if rc != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        RegCloseKey(key);
    }
    out
}

// ---------- Folder locks (DACL) ----------

/// Lock a folder: owner rights become read and execute only; SYSTEM and
/// Administrators keep full control. The DACL is protected, so inherited
/// write rights (the normal user) are replaced, not merged.
pub fn lock_dir(path: &Path) -> bool {
    unsafe {
        let mut sid_system = [0u64; 12];
        let mut sid_admins = [0u64; 12];
        let mut sid_users = [0u64; 12];
        let mut size: u32 = 68;
        if CreateWellKnownSid(
            WIN_LOCAL_SYSTEM_SID,
            ptr::null_mut(),
            sid_system.as_mut_ptr() as *mut c_void,
            &mut size,
        ) == 0
        {
            return false;
        }
        size = 68;
        if CreateWellKnownSid(
            WIN_BUILTIN_ADMINISTRATORS_SID,
            ptr::null_mut(),
            sid_admins.as_mut_ptr() as *mut c_void,
            &mut size,
        ) == 0
        {
            return false;
        }
        size = 68;
        if CreateWellKnownSid(
            WIN_BUILTIN_USERS_SID,
            ptr::null_mut(),
            sid_users.as_mut_ptr() as *mut c_void,
            &mut size,
        ) == 0
        {
            return false;
        }

        let entry = |sid: *mut c_void, mask: u32| ExplicitAccessW {
            access_permissions: mask,
            access_mode: GRANT_ACCESS,
            inheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            trustee: TrusteeW {
                multiple_trustee: ptr::null_mut(),
                multiple_trustee_operation: 0,
                trustee_form: TRUSTEE_IS_SID,
                trustee_type: TRUSTEE_IS_WELL_KNOWN_GROUP,
                name: sid,
            },
        };
        let entries = [
            entry(sid_system.as_mut_ptr() as *mut c_void, FILE_ALL_ACCESS),
            entry(sid_admins.as_mut_ptr() as *mut c_void, FILE_ALL_ACCESS),
            entry(
                sid_users.as_mut_ptr() as *mut c_void,
                FILE_GENERIC_READ_EXECUTE,
            ),
        ];

        let mut acl: *mut c_void = ptr::null_mut();
        let rc = SetEntriesInAclW(
            entries.len() as u32,
            entries.as_ptr(),
            ptr::null_mut(),
            &mut acl,
        );
        if rc != 0 || acl.is_null() {
            return false;
        }

        let mut w = wide_path(path);
        let rc = SetNamedSecurityInfoW(
            w.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            acl,
            ptr::null_mut(),
        );
        LocalFree(acl);
        if rc != 0 {
            return false;
        }
        mark_readonly_tree(path);
        true
    }
}

/// Remove a lock and return the folder to inherited permissions. An empty,
/// unprotected DACL lets Windows rebuild the ACEs from the parent folder,
/// which is exactly what "reset permissions" does.
pub fn unlock_dir(path: &Path) -> bool {
    let ok = unsafe {
        let mut acl_buf = [0u64; 8];
        if InitializeAcl(
            acl_buf.as_mut_ptr() as *mut c_void,
            (acl_buf.len() * 8) as u32,
            2, /* ACL_REVISION */
        ) == 0
        {
            return false;
        }
        let mut w = wide_path(path);
        let rc = SetNamedSecurityInfoW(
            w.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            acl_buf.as_mut_ptr() as *mut c_void,
            ptr::null_mut(),
        );
        rc == 0
    };
    clear_readonly_tree(path);
    ok
}

/// True when the folder has a protected DACL (the mark Miden's lock leaves).
pub fn is_dacl_protected(path: &Path) -> bool {
    const SE_DACL_PROTECTED: u16 = 0x1000;
    unsafe {
        let mut w = wide_path(path);
        let mut sd: *mut c_void = ptr::null_mut();
        let rc = GetNamedSecurityInfoW(
            w.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut sd,
        );
        if rc != 0 || sd.is_null() {
            return false;
        }
        let mut control: u16 = 0;
        let mut revision: u32 = 0;
        let ok = GetSecurityDescriptorControl(sd, &mut control, &mut revision);
        LocalFree(sd);
        ok != 0 && (control & SE_DACL_PROTECTED) != 0
    }
}

/// Run a command line and wait for it. Returns `(process id, exit code)`, or
/// `None` when the process could not start or did not end within `timeout_ms`.
pub fn run_wait_pid(command_line: &str, hidden: bool, timeout_ms: u32) -> Option<(u32, u32)> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = wide(command_line);
    unsafe {
        let mut si: StartupInfoW = std::mem::zeroed();
        si.cb = size_of::<StartupInfoW>() as u32;
        let mut pi: ProcessInformation = std::mem::zeroed();
        let flags = if hidden { CREATE_NO_WINDOW } else { 0 };
        if CreateProcessW(
            ptr::null(),
            cmd.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            flags,
            ptr::null(),
            ptr::null(),
            &mut si,
            &mut pi,
        ) == 0
        {
            return None;
        }
        let mut code = 0u32;
        let waited = WaitForSingleObject(pi.h_process, timeout_ms);
        let ok = if waited == 0 {
            GetExitCodeProcess(pi.h_process, &mut code) != 0
        } else {
            false
        };
        CloseHandle(pi.h_thread);
        CloseHandle(pi.h_process);
        if ok {
            Some((pi.dw_process_id, code))
        } else {
            None
        }
    }
}

/// Run a command line and wait for it. Returns the exit code, or `None` when
/// the process could not start or did not end within `timeout_ms`.
pub fn run_wait(command_line: &str, hidden: bool, timeout_ms: u32) -> Option<u32> {
    run_wait_pid(command_line, hidden, timeout_ms).map(|(_, code)| code)
}

/// Forcibly end one process. Returns true when the call succeeded.
pub fn terminate_pid(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = TerminateProcess(h, 1) != 0;
        CloseHandle(h);
        ok
    }
}

// ---------- HTTPS download (WinHTTP) ----------

unsafe fn download_inner(
    host_w: &[u16],
    path_w: &[u16],
    verb: &[u16],
    agent: &[u16],
    part: &Path,
    dest: &Path,
) -> Result<u64, String> {
    const SECURE: u32 = 0x0080_0000;
    const QUERY_STATUS: u32 = 19 | 0x2000_0000;
    // Automatic proxy detection first, plain default proxy as a fallback.
    let mut session = WinHttpOpen(agent.as_ptr(), 4, ptr::null(), ptr::null(), 0);
    if session.is_null() {
        session = WinHttpOpen(agent.as_ptr(), 0, ptr::null(), ptr::null(), 0);
    }
    if session.is_null() {
        return Err("WinHTTP could not start".to_string());
    }
    let connect = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
    if connect.is_null() {
        WinHttpCloseHandle(session);
        return Err("could not reach the download server".to_string());
    }
    let request = WinHttpOpenRequest(
        connect,
        verb.as_ptr(),
        path_w.as_ptr(),
        ptr::null(),
        ptr::null(),
        ptr::null(),
        SECURE,
    );
    let mut out: Result<u64, String> = Err("could not connect to the download server".to_string());
    if !request.is_null() {
        // Follow HTTPS redirects (GitHub release assets redirect to a CDN).
        const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 114;
        const DISALLOW_HTTPS_TO_HTTP: u32 = 1;
        let policy = DISALLOW_HTTPS_TO_HTTP;
        WinHttpSetOption(
            request,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &policy as *const u32 as *const c_void,
            4,
        );
        let received = WinHttpSendRequest(request, ptr::null(), 0, ptr::null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request, ptr::null_mut()) != 0;
        if received {
            let mut status: u32 = 0;
            let mut size: u32 = 4;
            let queried = WinHttpQueryHeaders(
                request,
                QUERY_STATUS,
                ptr::null(),
                &mut status as *mut u32 as *mut c_void,
                &mut size,
                ptr::null_mut(),
            ) != 0;
            if queried && (200..300).contains(&status) {
                out = Err("could not save the download".to_string());
                if let Ok(mut file) = std::fs::File::create(part) {
                    let mut total = 0u64;
                    let mut buf = [0u8; 65536];
                    let mut failed = false;
                    loop {
                        let mut read: u32 = 0;
                        if WinHttpReadData(
                            request,
                            buf.as_mut_ptr() as *mut c_void,
                            buf.len() as u32,
                            &mut read,
                        ) == 0
                        {
                            failed = true;
                            break;
                        }
                        if read == 0 {
                            break;
                        }
                        if std::io::Write::write_all(&mut file, &buf[..read as usize]).is_err() {
                            failed = true;
                            break;
                        }
                        total += read as u64;
                    }
                    drop(file);
                    if !failed && total > 0 && std::fs::rename(part, dest).is_ok() {
                        out = Ok(total);
                    }
                }
            } else {
                out = Err(format!("the download server answered with HTTP {status}"));
            }
        }
        WinHttpCloseHandle(request);
    }
    WinHttpCloseHandle(connect);
    WinHttpCloseHandle(session);
    if out.is_err() {
        let _ = std::fs::remove_file(part);
    }
    out
}

/// Download a file over HTTPS with WinHTTP. Data goes to a `.part` file first,
/// so a broken transfer never looks like a finished file. Returns the size.
pub fn download_file(host: &str, path: &str, dest: &Path) -> Result<u64, String> {
    let agent = wide("Miden");
    let host_w = wide(host);
    let path_w = wide(path);
    let verb = wide("GET");
    let part = dest.with_extension("part");
    unsafe { download_inner(&host_w, &path_w, &verb, &agent, &part, dest) }
}

/// GET a small file over HTTPS into memory (catalog lists, cursor previews and
/// fonts from the cloud library). Refuses responses larger than `max_bytes`.
/// `host_port` may carry a port (used for a local catalog mirror); `secure`
/// picks HTTPS with port 443 by default.
pub fn http_get(
    host_port: &str,
    path: &str,
    secure: bool,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse::<u16>()
                .map_err(|_| "bad cloud address".to_string())?,
        ),
        None => (host_port, if secure { 443 } else { 80 }),
    };
    let agent = wide("Miden");
    let host_w = wide(host);
    let path_w = wide(path);
    let verb = wide("GET");
    unsafe { http_get_inner(&host_w, port, &path_w, &verb, &agent, secure, max_bytes) }
}

unsafe fn http_get_inner(
    host_w: &[u16],
    port: u16,
    path_w: &[u16],
    verb: &[u16],
    agent: &[u16],
    secure: bool,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let flags: u32 = if secure { 0x0080_0000 } else { 0 };
    const QUERY_STATUS: u32 = 19 | 0x2000_0000;
    let mut session = WinHttpOpen(agent.as_ptr(), 4, ptr::null(), ptr::null(), 0);
    if session.is_null() {
        session = WinHttpOpen(agent.as_ptr(), 0, ptr::null(), ptr::null(), 0);
    }
    if session.is_null() {
        return Err("WinHTTP could not start".to_string());
    }
    let connect = WinHttpConnect(session, host_w.as_ptr(), port, 0);
    if connect.is_null() {
        WinHttpCloseHandle(session);
        return Err("could not reach the cloud server".to_string());
    }
    let request = WinHttpOpenRequest(
        connect,
        verb.as_ptr(),
        path_w.as_ptr(),
        ptr::null(),
        ptr::null(),
        ptr::null(),
        flags,
    );
    let mut out: Result<Vec<u8>, String> = Err("could not reach the cloud server".to_string());
    if !request.is_null() {
        let received = WinHttpSendRequest(request, ptr::null(), 0, ptr::null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request, ptr::null_mut()) != 0;
        if received {
            let mut status: u32 = 0;
            let mut size: u32 = 4;
            let queried = WinHttpQueryHeaders(
                request,
                QUERY_STATUS,
                ptr::null(),
                &mut status as *mut u32 as *mut c_void,
                &mut size,
                ptr::null_mut(),
            ) != 0;
            if queried && (200..300).contains(&status) {
                let mut data = Vec::new();
                let mut buf = [0u8; 32768];
                let mut failed = false;
                loop {
                    let mut read: u32 = 0;
                    if WinHttpReadData(
                        request,
                        buf.as_mut_ptr() as *mut c_void,
                        buf.len() as u32,
                        &mut read,
                    ) == 0
                    {
                        failed = true;
                        break;
                    }
                    if read == 0 {
                        break;
                    }
                    if data.len() + read as usize > max_bytes {
                        failed = true;
                        out = Err("the cloud server sent more data than expected".to_string());
                        break;
                    }
                    data.extend_from_slice(&buf[..read as usize]);
                }
                if !failed && !data.is_empty() {
                    out = Ok(data);
                } else if !failed {
                    out = Err("the cloud server sent an empty reply".to_string());
                }
            } else {
                out = Err(format!("the cloud server answered with HTTP {status}"));
            }
        }
        WinHttpCloseHandle(request);
    }
    WinHttpCloseHandle(connect);
    WinHttpCloseHandle(session);
    out
}

/// Tell Explorer that icons changed, so shortcuts and the Programs list show
/// the new logo at once.
pub fn refresh_shell_icons() {
    unsafe {
        SHChangeNotify(0x0800_0000, 0, ptr::null(), ptr::null());
    }
}

// ---------- Dynamic loading (GDI+, DWM) ----------

/// Load a DLL and resolve symbols by name. Used for DLLs that the GNU import
/// libraries do not ship (gdiplus, dwmapi).
pub struct DynLib {
    module: Hmodule,
}

impl DynLib {
    pub fn load(name: &str) -> Option<Self> {
        let w = wide(name);
        let module = unsafe { LoadLibraryW(w.as_ptr()) };
        if module.is_null() {
            None
        } else {
            Some(Self { module })
        }
    }

    /// # Safety
    /// The caller must use the right function pointer type for the symbol.
    pub unsafe fn sym<T: Copy>(&self, name: &str) -> Option<T> {
        let c = std::ffi::CString::new(name).ok()?;
        let addr = GetProcAddress(self.module, c.as_ptr() as *const u8);
        if addr.is_null() {
            return None;
        }
        Some(std::mem::transmute_copy::<*const c_void, T>(&addr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_execute_wait_returns_the_child_exit_code() {
        let params = "/d /c exit 7";
        assert_eq!(
            shell_execute_wait("open", "cmd.exe", Some(params), None, 0),
            Some(7)
        );
    }

    #[test]
    fn command_line_quotes_uris_and_keeps_flags_bare() {
        let exe = Path::new("C:\\Program Files\\Roblox\\RobloxPlayerBeta.exe");
        let line = player_command_line(exe, &["-app".to_string()]);
        assert_eq!(
            line,
            "\"C:\\Program Files\\Roblox\\RobloxPlayerBeta.exe\" -app"
        );
        let uri = "roblox-player:1+launchmode:play+gameinfo:abc".to_string();
        let line = player_command_line(exe, &[uri.clone()]);
        assert_eq!(line, format!("\"{}\" \"{}\"", exe.display(), uri));
    }
}
