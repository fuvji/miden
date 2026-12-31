//! Reopen logic for a second launch: find the open copy's window and ask it to
//! come back, even when it is hidden during a game session. The Win32 calls
//! sit behind `Host`, so the decision logic is tested headless with a fake.

/// How many times the window search is retried before giving up.
pub const SEARCH_TRIES: u32 = 80;

/// The per-program-folder lock name. It is derived from the exe path, so it is
/// the same across silent self-updates and separate from other installs.
pub fn lock_name(exe: &str) -> String {
    // Same mix as before this code moved here: mul then xor over UTF-16 units.
    let mut label = 0u64;
    for unit in exe.encode_utf16() {
        label = label.wrapping_mul(1099511628211) ^ u64::from(unit);
    }
    format!("Local\\Miden-{:016x}", label)
}

/// The outside world the reopen logic needs: the single-instance lock, the
/// window search and the "come back" message.
pub trait Host {
    /// Take the lock for `name`. True when another copy already holds it.
    fn already_open(&mut self, name: &str) -> bool;
    /// The open copy's main window, visible or hidden, or None if not up yet.
    fn find_window(&mut self) -> Option<usize>;
    /// Ask the window to come back: reopen message, show if hidden, bring to
    /// the front.
    fn reopen(&mut self, window: usize);
    /// Wait a short moment before the next window search.
    fn pause(&mut self);
}

/// The open copy is there: find its window, retry briefly while it starts up,
/// and ask it to come back. Returns true when the window was found and asked.
pub fn reopen_open_copy<H: Host>(host: &mut H) -> bool {
    for _ in 0..SEARCH_TRIES {
        if let Some(window) = host.find_window() {
            host.reopen(window);
            return true;
        }
        host.pause();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        open: bool,
        windows: Vec<Option<usize>>,
        reopened: Vec<usize>,
        pauses: u32,
        locks: Vec<String>,
    }

    impl Fake {
        fn new(open: bool, windows: Vec<Option<usize>>) -> Fake {
            Fake {
                open,
                windows,
                reopened: Vec::new(),
                pauses: 0,
                locks: Vec::new(),
            }
        }
    }

    impl Host for Fake {
        fn already_open(&mut self, name: &str) -> bool {
            self.locks.push(name.to_string());
            self.open
        }
        fn find_window(&mut self) -> Option<usize> {
            if self.windows.is_empty() {
                return None;
            }
            let first = self.windows.remove(0);
            if self.windows.is_empty() {
                self.windows.push(first);
            }
            first
        }
        fn reopen(&mut self, window: usize) {
            self.reopened.push(window);
        }
        fn pause(&mut self) {
            self.pauses += 1;
        }
    }

    #[test]
    fn lock_name_is_stable_and_per_path() {
        let a = lock_name(r"C:\Games\Miden\Miden.exe");
        assert_eq!(a, lock_name(r"C:\Games\Miden\Miden.exe"));
        assert!(a.starts_with("Local\\Miden-") && a.len() == "Local\\Miden-".len() + 16);
        assert_ne!(a, lock_name(r"C:\Other\Miden.exe"));
        // Same label as 1.17.8: mul then xor over the exe path UTF-16 units.
        let mut h = 0u64;
        for u in "ab".encode_utf16() {
            h = h.wrapping_mul(1099511628211) ^ u64::from(u);
        }
        assert_eq!(
            lock_name("ab"),
            format!("Local\\Miden-{:016x}", h),
            "lock label must stay the same as 1.17.8"
        );
    }

    #[test]
    fn first_launch_keeps_running() {
        let mut fake = Fake::new(false, vec![Some(7)]);
        assert!(!fake.already_open("Local\\Miden-0000000000000001"));
        assert!(fake.reopened.is_empty() && fake.pauses == 0);
        assert_eq!(fake.locks.len(), 1);
    }

    #[test]
    fn second_launch_asks_the_open_window_to_come_back() {
        let mut fake = Fake::new(true, vec![Some(42)]);
        assert!(fake.already_open("lock"));
        assert!(reopen_open_copy(&mut fake));
        assert_eq!(fake.reopened, vec![42]);
        assert_eq!(fake.pauses, 0);
    }

    #[test]
    fn window_is_retried_while_the_open_copy_starts_up() {
        // Hidden window: not found at first, appears on the third look.
        let mut fake = Fake::new(true, vec![None, None, Some(9)]);
        assert!(reopen_open_copy(&mut fake));
        assert_eq!(fake.reopened, vec![9]);
        assert_eq!(fake.pauses, 2);
    }

    #[test]
    fn missing_window_still_hands_off_after_all_tries() {
        // Lock held but no window ever shows: the second launch exits anyway
        // and never sends the message.
        let mut fake = Fake::new(true, vec![None]);
        assert!(!reopen_open_copy(&mut fake));
        assert!(fake.reopened.is_empty());
        assert_eq!(fake.pauses, SEARCH_TRIES);
    }
}
