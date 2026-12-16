//! DaVinci Resolve live connector supporting both:
//! - **Internal Lua Bridge** (`Workspace -> Scripts -> Cadence Bridge`): works in both DaVinci Resolve **Free** and **Studio**.
//! - **External Python Scripting API** (`DaVinciResolveScript`): zero-click live connection in DaVinci Resolve **Studio**.
//!
//! `ResolveStudioAdapter::connect()` installs the Lua bridge automatically into Resolve's user scripts
//! folder and auto-selects whichever transport is active.

mod adapter;
mod bridge;
mod env;
#[cfg(test)]
mod tests;

pub use adapter::{ResolveBatchSyncItem, ResolveBatchSyncResult, ResolveStudioAdapter};
pub use bridge::{
    ensure_resolve_bridge_installed, is_resolve_bridge_installed, resolve_bridge_alive,
    resolve_bridge_dir, resolve_scripts_utility_dir,
};
pub use env::detect_resolve_env;

#[cfg(test)]
use adapter::parse_inspect_value;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Transport used to talk to DaVinci Resolve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolveTransport {
    /// Automatically prefer an active internal Lua Bridge, falling back to Studio Python API.
    Auto,
    /// Communicate via the in-app Lua bridge (`Workspace -> Scripts -> Cadence Bridge`).
    LuaBridge,
    /// Communicate via the external Python Scripting API (DaVinci Resolve Studio).
    StudioApi,
}

/// Detected DaVinci Resolve installation and scripting environment on this machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveEnvironment {
    pub python_bin: PathBuf,
    pub is_builtin_python: bool,
    pub script_api: Option<PathBuf>,
    pub script_lib: Option<PathBuf>,
    pub python_path: Option<PathBuf>,
    pub use_flatpak_host: bool,
}

/// Result of probing DaVinci Resolve Studio live scripting availability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveStatus {
    pub connected: bool,
    pub version: Option<String>,
    pub product: Option<String>,
    pub project_name: Option<String>,
    pub timeline_name: Option<String>,
    pub message: String,
}

/// Filename installed into DaVinci Resolve's `Fusion/Scripts/Utility/` directory.
pub const RESOLVE_BRIDGE_SCRIPT_NAME: &str = "Cadence Bridge.lua";

/// In-app Lua bridge script executed inside DaVinci Resolve (`Workspace -> Scripts -> Cadence Bridge`).
/// Works in both DaVinci Resolve **Free** and **Studio** with zero external Lua dependencies.
pub const RESOLVE_LUA_BRIDGE: &str = include_str!("scripts/cadence_bridge.lua");

pub(crate) const RESOLVE_BRIDGE_PY: &str = include_str!("scripts/resolve_bridge.py");
