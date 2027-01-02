//! Miden core: find Roblox, strip it, lock it, launch it.
//!
//! The crate has no external dependencies. All system work goes straight to
//! the operating system interfaces.

pub mod assets;
pub mod cloud;
pub mod custom;
pub mod deploy;
pub mod discover;
pub mod fps;
pub mod harden;
pub mod launch;
pub mod lock;
pub mod model;
pub mod ops;
#[cfg(windows)]
pub mod overlay;
pub mod payload;
pub mod png;
pub mod present;
pub mod reopen;
pub mod roblox_settings;
pub mod rules;
pub mod textsize;
pub mod tweaks;

#[cfg(unix)]
pub mod posix;
#[cfg(unix)]
pub mod unix;
#[cfg(unix)]
pub mod update;

#[cfg(windows)]
pub mod win;

#[cfg(windows)]
pub mod install;

#[cfg(windows)]
pub mod session;
