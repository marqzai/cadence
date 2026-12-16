use super::ResolveEnvironment;
use std::path::{Path, PathBuf};

/// Detect the best Python environment for DaVinci Resolve scripting on the current OS.
pub fn detect_resolve_env() -> ResolveEnvironment {
    let use_flatpak_host = Path::new("/.flatpak-info").exists();

    if let Ok(custom) = std::env::var("CADENCE_RESOLVE_PYTHON") {
        let p = PathBuf::from(custom.trim());
        if !p.as_os_str().is_empty() {
            return ResolveEnvironment {
                python_bin: p,
                is_builtin_python: true,
                script_api: None,
                script_lib: None,
                python_path: None,
                use_flatpak_host: false,
            };
        }
    }

    #[cfg(target_os = "linux")]
    {
        let builtin = PathBuf::from("/opt/resolve/bin/ResolvePython");
        let api = PathBuf::from("/opt/resolve/Developer/Scripting");
        let lib = PathBuf::from("/opt/resolve/libs/Fusion/fusionscript.so");
        let modules = api.join("Modules");
        let builtin_exists = if use_flatpak_host {
            Path::new("/run/host/opt/resolve/bin/ResolvePython").exists() || builtin.exists()
        } else {
            builtin.exists()
        };
        if builtin_exists {
            return ResolveEnvironment {
                python_bin: builtin,
                is_builtin_python: true,
                script_api: Some(api),
                script_lib: Some(lib),
                python_path: Some(modules),
                use_flatpak_host,
            };
        }
        return ResolveEnvironment {
            python_bin: PathBuf::from("python3"),
            is_builtin_python: false,
            script_api: Some(api),
            script_lib: Some(lib),
            python_path: Some(modules),
            use_flatpak_host,
        };
    }

    #[cfg(target_os = "macos")]
    {
        let builtin = PathBuf::from("/Applications/DaVinci Resolve/DaVinci Resolve.app/Contents/Applications/ResolvePython");
        let api = PathBuf::from("/Library/Application Support/Blackmagic Design/DaVinci Resolve/Developer/Scripting");
        let lib = PathBuf::from("/Applications/DaVinci Resolve/DaVinci Resolve.app/Contents/Libraries/Fusion/fusionscript.so");
        let modules = api.join("Modules");
        if builtin.exists() {
            return ResolveEnvironment {
                python_bin: builtin,
                is_builtin_python: true,
                script_api: Some(api),
                script_lib: Some(lib),
                python_path: Some(modules),
                use_flatpak_host: false,
            };
        }
        return ResolveEnvironment {
            python_bin: PathBuf::from("python3"),
            is_builtin_python: false,
            script_api: Some(api),
            script_lib: Some(lib),
            python_path: Some(modules),
            use_flatpak_host: false,
        };
    }

    #[cfg(target_os = "windows")]
    {
        let builtin = PathBuf::from(r"C:\Program Files\Blackmagic Design\DaVinci Resolve\ResolvePython\ResolvePython.exe");
        let program_data = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        let api = PathBuf::from(program_data).join(r"Blackmagic Design\DaVinci Resolve\Support\Developer\Scripting");
        let lib = PathBuf::from(r"C:\Program Files\Blackmagic Design\DaVinci Resolve\fusionscript.dll");
        let modules = api.join("Modules");
        if builtin.exists() {
            return ResolveEnvironment {
                python_bin: builtin,
                is_builtin_python: true,
                script_api: Some(api),
                script_lib: Some(lib),
                python_path: Some(modules),
                use_flatpak_host: false,
            };
        }
        return ResolveEnvironment {
            python_bin: PathBuf::from("python"),
            is_builtin_python: false,
            script_api: Some(api),
            script_lib: Some(lib),
            python_path: Some(modules),
            use_flatpak_host: false,
        };
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        ResolveEnvironment {
            python_bin: PathBuf::from("python3"),
            is_builtin_python: false,
            script_api: None,
            script_lib: None,
            python_path: None,
            use_flatpak_host: false,
        }
    }
}
