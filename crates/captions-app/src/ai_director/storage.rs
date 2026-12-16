use super::download::LLAMA_RELEASE_TAG;
use captions_core::project::AiModelTier;
use std::path::{Path, PathBuf};

pub fn ai_root_dir() -> PathBuf {
    captions_core::project::data_dir().join("ai")
}

pub fn ai_models_dir() -> PathBuf {
    ai_root_dir().join("models")
}

pub fn ai_bin_dir(vulkan: bool) -> PathBuf {
    ai_root_dir().join(if vulkan {
        format!("bin-vulkan-{LLAMA_RELEASE_TAG}")
    } else {
        format!("bin-cpu-{LLAMA_RELEASE_TAG}")
    })
}

pub fn model_path(tier: AiModelTier) -> PathBuf {
    ai_models_dir().join(tier.filename())
}

pub fn is_model_installed(tier: AiModelTier) -> bool {
    let p = model_path(tier);
    std::fs::metadata(&p).is_ok_and(|m| m.len() > 10 * 1024 * 1024)
}

pub fn installed_models() -> Vec<AiModelTier> {
    AiModelTier::ALL
        .into_iter()
        .filter(|&t| is_model_installed(t))
        .collect()
}

pub fn model_disk_bytes(tier: AiModelTier) -> u64 {
    std::fs::metadata(model_path(tier)).map(|m| m.len()).unwrap_or(0)
}

pub fn total_disk_bytes() -> u64 {
    dir_size_bytes(&ai_root_dir())
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut sum = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            sum = sum.saturating_add(dir_size_bytes(&p));
        } else if let Ok(m) = entry.metadata() {
            sum = sum.saturating_add(m.len());
        }
    }
    sum
}

pub fn delete_model(tier: AiModelTier) -> Result<(), String> {
    let p = model_path(tier);
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| format!("Falha ao remover modelo: {e}"))?;
    }
    let part = PathBuf::from(format!("{}.part", p.display()));
    let _ = std::fs::remove_file(part);
    Ok(())
}

pub fn format_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.2} GB", bytes as f64 / GB).replace('.', ",")
    } else if bytes as f64 >= MB {
        format!("{:.0} MB", bytes as f64 / MB)
    } else if bytes == 0 {
        "0 MB".to_string()
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}

pub fn find_llama_cli(vulkan: bool) -> Option<PathBuf> {
    let root = ai_bin_dir(vulkan);
    find_binary_recursive(&root, "llama-cli")
}

fn find_binary_recursive(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_binary_recursive(&p, name) {
                return Some(found);
            }
        } else if p.file_name().and_then(|s| s.to_str()) == Some(name) {
            return Some(p);
        }
    }
    None
}
