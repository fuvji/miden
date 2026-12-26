//! Folder locking. A locked folder is readable by everyone but writable only
//! by administrators, so Roblox (running as the normal user) cannot restore
//! anything Miden removed.

use std::path::Path;

/// Lock a folder tree. Returns true when the lock was applied.
pub fn lock(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    #[cfg(windows)]
    {
        crate::win::lock_dir(path)
    }
    #[cfg(unix)]
    {
        crate::unix::lock_tree(path, true)
    }
}

/// Remove a lock so Roblox and its updater can write again.
pub fn unlock(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    #[cfg(windows)]
    {
        crate::win::unlock_dir(path)
    }
    #[cfg(unix)]
    {
        crate::unix::lock_tree(path, false)
    }
}

/// True when the folder currently carries Miden's lock.
pub fn is_locked(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    #[cfg(windows)]
    {
        crate::win::is_dacl_protected(path)
    }
    #[cfg(unix)]
    {
        crate::unix::is_locked(path)
    }
}

/// Make a locked tree writable just long enough for Miden to change it.
/// Windows needs nothing here because Miden runs elevated.
pub fn prepare_modify(path: &Path) {
    #[cfg(unix)]
    {
        if path.exists() {
            crate::unix::make_writable(path);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}
