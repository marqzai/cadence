use super::{RESOLVE_BRIDGE_SCRIPT_NAME, RESOLVE_LUA_BRIDGE};
use crate::{ClientError, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// IPC directory shared between Cadence and `Cadence Bridge.lua` running inside DaVinci Resolve.
pub fn resolve_bridge_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("CADENCE_RESOLVE_BRIDGE_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("cadence").join("resolve-bridge");
            }
        }
        return std::env::temp_dir().join("cadence-resolve-bridge");
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home).join(".cache").join("cadence").join("resolve-bridge");
            }
        }
        std::env::temp_dir().join("cadence-resolve-bridge")
    }
}

/// DaVinci Resolve user scripts `Utility` folder where `Cadence Bridge.lua` is installed.
pub fn resolve_scripts_utility_dir() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").ok()?;
        if home.trim().is_empty() {
            return None;
        }
        Some(PathBuf::from(home).join(".local/share/DaVinciResolve/Fusion/Scripts/Utility"))
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").ok()?;
        if home.trim().is_empty() {
            return None;
        }
        Some(PathBuf::from(home).join("Library/Application Support/Blackmagic Design/DaVinci Resolve/Fusion/Scripts/Utility"))
    }
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var("APPDATA").ok()?;
        if appdata.trim().is_empty() {
            return None;
        }
        Some(PathBuf::from(appdata).join(r"Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility"))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

/// Install or update `Cadence Bridge.lua` inside DaVinci Resolve's user scripts directory.
/// Also ensures the local IPC directory exists.
pub fn ensure_resolve_bridge_installed() -> Result<PathBuf> {
    let ipc_dir = resolve_bridge_dir();
    let _ = std::fs::create_dir_all(&ipc_dir);

    let dir = resolve_scripts_utility_dir().ok_or_else(|| {
        ClientError::Remote("could not locate the DaVinci Resolve scripts directory".into())
    })?;
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(RESOLVE_BRIDGE_SCRIPT_NAME);
    let needs_write = match std::fs::read_to_string(&target) {
        Ok(existing) => existing != RESOLVE_LUA_BRIDGE,
        Err(_) => true,
    };
    if needs_write {
        std::fs::write(&target, RESOLVE_LUA_BRIDGE)?;
    }
    Ok(target)
}

/// Whether `Cadence Bridge.lua` is already installed in DaVinci Resolve's scripts directory.
pub fn is_resolve_bridge_installed() -> bool {
    resolve_scripts_utility_dir()
        .map(|d| d.join(RESOLVE_BRIDGE_SCRIPT_NAME).exists())
        .unwrap_or(false)
}

/// Whether `Cadence Bridge.lua` appears to be currently running inside DaVinci Resolve.
pub fn resolve_bridge_alive(bridge_dir: &Path) -> bool {
    let hb = bridge_dir.join("heartbeat.txt");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(raw) = std::fs::read_to_string(&hb) {
        if let Ok(ts) = raw.trim().parse::<u64>() {
            return now.saturating_sub(ts) <= 8;
        }
    }
    if let Ok(meta) = std::fs::metadata(&hb) {
        if let Ok(modified) = meta.modified() {
            if let Ok(age) = SystemTime::now().duration_since(modified) {
                return age <= Duration::from_secs(8);
            }
        }
    }
    false
}
