//! Shared data types for Miden.

use std::path::PathBuf;

/// Operating system family the client targets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    /// The platform this binary was built for.
    pub const fn current() -> Self {
        #[cfg(windows)]
        {
            Platform::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Platform::MacOs
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            Platform::Linux
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Platform::Windows => "Windows",
            Platform::MacOs => "macOS",
            Platform::Linux => "Linux",
        }
    }
}

/// How the player process is started for an installation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Runner {
    /// Start the player binary directly (Windows, macOS, custom root).
    Direct,
    /// `vinegar player run` from a native Vinegar install.
    Vinegar,
    /// `flatpak run org.vinegarhq.Vinegar player run`.
    VinegarFlatpak,
    /// Sober Flatpak (`flatpak run org.vinegarhq.Sober`).
    Sober,
    /// Mocktail, native or Flatpak (`space.bigrat.mocktail`).
    Mocktail,
    /// A Windows Player build inside a Wine or Proton prefix.
    Wine,
    /// A user supplied command from `MIDEN_RUNNER`.
    Custom,
}

impl Runner {
    pub const fn label(self) -> &'static str {
        match self {
            Runner::Direct => "direct",
            Runner::Vinegar => "vinegar",
            Runner::VinegarFlatpak => "vinegar (flatpak)",
            Runner::Sober => "sober",
            Runner::Mocktail => "mocktail",
            Runner::Wine => "wine",
            Runner::Custom => "custom",
        }
    }

    /// True for clients whose files Miden does not edit (Android clients in
    /// Sober and Mocktail).
    pub const fn is_client_app(self) -> bool {
        matches!(self, Runner::Sober | Runner::Mocktail)
    }
}

/// A detected Roblox Player installation (one version folder or app bundle).
#[derive(Clone, Debug)]
pub struct Install {
    pub platform: Platform,
    /// `version-<hash>` on Windows and Linux, or the bundle version on macOS.
    pub version: String,
    /// Version folder (Windows/Linux) or `Roblox.app/Contents` (macOS).
    pub root: PathBuf,
    /// Folder that holds `content`, `ExtraContent`, `PlatformContent`, `shaders` and `ssl`.
    pub res: PathBuf,
    /// Folder that receives `ClientAppSettings.json`.
    pub settings: PathBuf,
    /// Player executable.
    pub player: PathBuf,
    pub runner: Runner,
}

impl Install {
    pub fn content(&self) -> PathBuf {
        self.res.join("content")
    }

    pub fn extra_content(&self) -> PathBuf {
        self.res.join("ExtraContent")
    }

    pub fn platform_content(&self) -> PathBuf {
        self.res.join("PlatformContent")
    }

    pub fn shaders(&self) -> PathBuf {
        self.res.join("shaders")
    }

    pub fn ssl(&self) -> PathBuf {
        self.res.join("ssl")
    }

    pub fn cursors(&self) -> PathBuf {
        self.res.join("content").join("textures").join("Cursors")
    }

    /// Every folder Miden modifies and therefore locks. The `ssl` folder is
    /// erased instead of locked, so it is not in this list. The version root
    /// is locked too, so nothing (WebView2, installers, caches) can be recreated
    /// next to RobloxPlayerBeta.exe.
    pub fn locked_dirs(&self) -> Vec<PathBuf> {
        vec![
            self.extra_content(),
            self.platform_content(),
            self.shaders(),
            self.content(),
            self.cursors(),
            self.settings.clone(),
            self.res.clone(),
        ]
    }
}

/// Result of an optimize, restore or uninstall run.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Human readable lines for each change that was made.
    pub steps: Vec<String>,
    /// Notes that are not changes (errors that were tolerated, hints).
    pub notes: Vec<String>,
    pub removed_bytes: u64,
    pub removed_items: u64,
    pub locked: u32,
    pub changed: bool,
}

impl Report {
    pub fn step(&mut self, line: impl Into<String>) {
        self.steps.push(line.into());
        self.changed = true;
    }

    pub fn note(&mut self, line: impl Into<String>) {
        self.notes.push(line.into());
    }
}

/// `12.3 MB` style size string using binary units.
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}
