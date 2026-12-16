use super::{
    ai_bin_dir, ai_models_dir, ai_root_dir, find_llama_cli, is_model_installed, model_path,
};
use captions_core::project::AiModelTier;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub(super) const LLAMA_RELEASE_TAG: &str = "b13335";
const LLAMA_VULKAN_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-ubuntu-vulkan-x64.tar.gz";
const LLAMA_CPU_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-ubuntu-x64.tar.gz";

#[derive(Clone, Debug)]
pub enum AiDownloadEvent {
    Progress {
        tier: AiModelTier,
        stage: String,
        fraction: f32,
    },
    Done {
        tier: AiModelTier,
    },
    Cancelled,
    Error(String),
}

pub fn download_runtime_and_model(
    tier: AiModelTier,
    use_vulkan: bool,
    cancel: Arc<AtomicBool>,
    mut emit: impl FnMut(AiDownloadEvent),
) {
    if let Err(e) = std::fs::create_dir_all(ai_models_dir()) {
        emit(AiDownloadEvent::Error(format!(
            "Could not create models directory: {e}"
        )));
        return;
    }

    // 1. Ensure llama.cpp runtime binary (Vulkan or CPU)
    if find_llama_cli(use_vulkan).is_none() {
        let runtime_label = if use_vulkan {
            "Downloading AI runtime (Vulkan + CPU)..."
        } else {
            "Downloading AI runtime (CPU)..."
        };
        emit(AiDownloadEvent::Progress {
            tier,
            stage: runtime_label.to_string(),
            fraction: 0.02,
        });
        let url = if use_vulkan { LLAMA_VULKAN_URL } else { LLAMA_CPU_URL };
        let tar_dest = ai_root_dir().join(if use_vulkan {
            "llama-runtime-vulkan.tar.gz"
        } else {
            "llama-runtime-cpu.tar.gz"
        });
        match download_file_with_progress(url, &tar_dest, &cancel, |f| {
            emit(AiDownloadEvent::Progress {
                tier,
                stage: format!("{runtime_label} {:.0}%", f * 100.0),
                fraction: 0.02 + f * 0.13,
            });
        }) {
            Ok(()) => {}
            Err(DownloadErr::Cancelled) => {
                emit(AiDownloadEvent::Cancelled);
                return;
            }
            Err(DownloadErr::Failed(msg)) => {
                emit(AiDownloadEvent::Error(format!(
                    "Failed to download AI runtime: {msg}"
                )));
                return;
            }
        }

        emit(AiDownloadEvent::Progress {
            tier,
            stage: "Extracting AI runtime...".to_string(),
            fraction: 0.16,
        });
        let bin_dir = ai_bin_dir(use_vulkan);
        if let Err(e) = std::fs::create_dir_all(&bin_dir) {
            emit(AiDownloadEvent::Error(format!("Error preparing runtime folder: {e}")));
            return;
        }
        let status = Command::new("tar")
            .args(["-xzf"])
            .arg(&tar_dest)
            .args(["-C"])
            .arg(&bin_dir)
            .status();
        let _ = std::fs::remove_file(&tar_dest);
        match status {
            Ok(s) if s.success() => {}
            Ok(s) => {
                emit(AiDownloadEvent::Error(format!(
                    "Failed to extract AI runtime (code {s})."
                )));
                return;
            }
            Err(e) => {
                emit(AiDownloadEvent::Error(format!(
                    "Could not execute tar: {e}"
                )));
                return;
            }
        }
        if let Some(cli) = find_llama_cli(use_vulkan) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(meta) = std::fs::metadata(&cli) {
                    let mut perm = meta.permissions();
                    perm.set_mode(0o755);
                    let _ = std::fs::set_permissions(&cli, perm);
                }
            }
        } else {
            emit(AiDownloadEvent::Error(
                "Runtime extracted but llama-cli executable was not found.".to_string(),
            ));
            return;
        }
    }

    // 2. Download GGUF model if not already installed
    if !is_model_installed(tier) {
        let dest = model_path(tier);
        let stage_base = format!("Downloading {} ({})", tier.short_label(), tier.approx_size_label());
        emit(AiDownloadEvent::Progress {
            tier,
            stage: format!("{stage_base}..."),
            fraction: 0.18,
        });
        match download_file_with_progress(tier.download_url(), &dest, &cancel, |f| {
            emit(AiDownloadEvent::Progress {
                tier,
                stage: format!("{stage_base} — {:.0}%", f * 100.0),
                fraction: 0.18 + f * 0.80,
            });
        }) {
            Ok(()) => {}
            Err(DownloadErr::Cancelled) => {
                emit(AiDownloadEvent::Cancelled);
                return;
            }
            Err(DownloadErr::Failed(msg)) => {
                emit(AiDownloadEvent::Error(format!(
                    "Failed to download {} model: {msg}",
                    tier.short_label()
                )));
                return;
            }
        }
    }

    emit(AiDownloadEvent::Done { tier });
}

enum DownloadErr {
    Cancelled,
    Failed(String),
}

fn download_file_with_progress(
    url: &str,
    dest: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(f32),
) -> Result<(), DownloadErr> {
    if cancel.load(Ordering::Relaxed) {
        return Err(DownloadErr::Cancelled);
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| DownloadErr::Failed(e.to_string()))?;
    }
    let part = PathBuf::from(format!("{}.part", dest.display()));

    let mut child = Command::new("curl")
        .args([
            "-fL",
            "--retry",
            "2",
            "--connect-timeout",
            "20",
            "--continue-at",
            "-",
            "-#",
            "-o",
        ])
        .arg(&part)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| DownloadErr::Failed(format!("curl unavailable: {e}")))?;

    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| DownloadErr::Failed("curl stderr unavailable".into()))?;

    let mut buf = [0u8; 256];
    let mut line = String::new();
    let mut last_pct = -1.0f32;
    let mut last_err_line = String::new();

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(DownloadErr::Cancelled);
        }
        match stderr.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let chunk = String::from_utf8_lossy(&buf[..n]);
                for ch in chunk.chars() {
                    if ch == '\r' || ch == '\n' {
                        let trimmed = line.trim();
                        if let Some(pct) = parse_curl_percent(trimmed) {
                            if (pct - last_pct).abs() >= 0.005 {
                                last_pct = pct;
                                on_progress(pct);
                            }
                        } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
                            last_err_line = trimmed.to_string();
                        }
                        line.clear();
                    } else {
                        line.push(ch);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(DownloadErr::Failed(e.to_string()));
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| DownloadErr::Failed(e.to_string()))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(DownloadErr::Cancelled);
    }
    if !status.success() {
        let detail = if last_err_line.is_empty() {
            format!("curl exited with status {status}")
        } else {
            last_err_line
        };
        return Err(DownloadErr::Failed(detail));
    }

    std::fs::rename(&part, dest)
        .map_err(|e| DownloadErr::Failed(format!("Error finalizing file: {e}")))?;
    on_progress(1.0);
    Ok(())
}

pub(super) fn parse_curl_percent(s: &str) -> Option<f32> {
    let pct_idx = s.rfind('%')?;
    let before = &s[..pct_idx];
    let token = before.split_whitespace().last()?;
    let val: f32 = token.replace(',', ".").parse().ok()?;
    if (0.0..=100.0).contains(&val) {
        Some((val / 100.0).clamp(0.0, 1.0))
    } else {
        None
    }
}
