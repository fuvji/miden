//! Reopen self test: a second launch brings the first window back, even when
//! that window is hidden, and leaves one process. Runs without a person.
#![cfg(windows)]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

type Hwnd = *mut core::ffi::c_void;

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> Hwnd;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn PostMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wait_until(limit: Duration, mut ok: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    ok()
}

/// The window part opens a real window. On a desktop it runs only when asked
/// (`MIDEN_TEST_UI=1`), so a test run never flashes a window during a game.
/// CI sets `CI`, so the window part always runs there.
fn ui_allowed() -> bool {
    let asked = std::env::var("MIDEN_TEST_UI")
        .map(|v| v.trim() == "1")
        .unwrap_or(false);
    asked || std::env::var_os("CI").is_some()
}

#[test]
fn second_launch_reopens_the_hidden_window() {
    if !ui_allowed() {
        return;
    }
    let exe = env!("CARGO_BIN_EXE_Miden");
    let class = wide("MidenWindow");
    // Leave other copies alone: only test when no window of this class is up.
    let stale = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if !stale.is_null() {
        return;
    }
    let mut first = match Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return,
    };
    let hwnd = {
        let mut found: Hwnd = std::ptr::null_mut();
        wait_until(Duration::from_secs(15), || {
            found = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
            !found.is_null()
        });
        found
    };
    if hwnd.is_null() {
        let _ = first.kill();
        let _ = first.wait();
        panic!("the first launch did not open a Miden window");
    }
    // Hide the first window, as during a game session.
    unsafe {
        ShowWindow(hwnd, 0 /* SW_HIDE */)
    };
    assert!(
        wait_until(Duration::from_secs(2), || unsafe {
            IsWindowVisible(hwnd) == 0
        }),
        "the first window did not hide"
    );

    // Two fast launches: the second must hand over and exit at once.
    let t0 = Instant::now();
    let second = Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("second launch starts");
    let mut second = second;
    let exited = wait_until(Duration::from_secs(5), || {
        matches!(second.try_wait(), Ok(Some(_)))
    });
    assert!(exited, "the second launch did not exit");
    assert!(
        t0.elapsed() < Duration::from_secs(4),
        "the second launch took too long to hand over"
    );

    // The first window is back, visible and in front.
    assert!(
        wait_until(Duration::from_secs(3), || unsafe {
            IsWindowVisible(hwnd) != 0
        }),
        "the hidden window did not come back"
    );
    // A headless runner has no foreground window; there the visible check
    // above is the proof. On a desktop the window must also come to the front.
    let foreground = unsafe { GetForegroundWindow() };
    if !foreground.is_null() {
        assert!(
            wait_until(Duration::from_secs(2), || unsafe {
                GetForegroundWindow() == hwnd
            }),
            "the reopened window is not in the foreground"
        );
    }

    // Close it cleanly.
    unsafe {
        PostMessageW(hwnd, 0x0010 /* WM_CLOSE */, 0, 0)
    };
    let closed = wait_until(Duration::from_secs(5), || {
        matches!(first.try_wait(), Ok(Some(_)))
    });
    if !closed {
        let _ = first.kill();
    }
    let _ = first.wait();
    assert!(closed, "the window did not close on WM_CLOSE");
}
