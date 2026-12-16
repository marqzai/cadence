use captions_core::project::{AiAccelMode, AiModelTier};
use std::path::Path;

// ── Hardware Detection ──────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct HardwareInfo {
    pub ram_gb: f32,
    pub cpu_threads: usize,
    pub has_vulkan: bool,
    pub has_discrete_gpu: bool,
    pub gpu_label: Option<String>,
}

impl HardwareInfo {
    pub fn detect() -> Self {
        let ram_gb = read_ram_gb().unwrap_or(8.0);
        let cpu_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let (has_discrete_gpu, gpu_label) = detect_drm_gpu();
        let has_render_node = Path::new("/dev/dri").read_dir().ok().is_some_and(|mut it| {
            it.any(|e| {
                e.ok()
                    .and_then(|d| d.file_name().into_string().ok())
                    .is_some_and(|n| n.starts_with("renderD"))
            })
        });
        let has_vulkan_lib = [
            "/usr/lib/x86_64-linux-gnu/libvulkan.so.1",
            "/usr/lib/aarch64-linux-gnu/libvulkan.so.1",
            "/usr/lib64/libvulkan.so.1",
            "/usr/lib/libvulkan.so.1",
        ]
        .iter()
        .any(|p| Path::new(p).exists());
        let has_vulkan = has_render_node && has_vulkan_lib;

        Self {
            ram_gb,
            cpu_threads,
            has_vulkan,
            has_discrete_gpu,
            gpu_label,
        }
    }

    pub fn recommended_tier(&self) -> AiModelTier {
        if self.ram_gb >= 14.0 && (self.has_discrete_gpu || (self.has_vulkan && self.cpu_threads >= 8))
        {
            AiModelTier::Accurate
        } else if self.ram_gb >= 7.5 {
            AiModelTier::Balanced
        } else {
            AiModelTier::Light
        }
    }

    pub fn should_use_vulkan(&self, accel: AiAccelMode) -> bool {
        match accel {
            AiAccelMode::Auto => self.has_vulkan,
            AiAccelMode::CpuOnly => false,
            AiAccelMode::VulkanGpu => true,
        }
    }

    pub fn summary_line(&self) -> String {
        let gpu = if self.has_vulkan {
            match &self.gpu_label {
                Some(label) => format!("Vulkan GPU ({label})"),
                None => "Vulkan GPU detected".to_string(),
            }
        } else {
            "CPU only (compatible)".to_string()
        };
        format!("{:.0} GB RAM · {} cores · {}", self.ram_gb.round(), self.cpu_threads, gpu)
    }
}

fn read_ram_gb() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb as f32 / (1024.0 * 1024.0));
        }
    }
    None
}

fn detect_drm_gpu() -> (bool, Option<String>) {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return (false, None);
    };
    let mut best_label: Option<String> = None;
    let mut discrete = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else { continue };
        if !name_str.starts_with("card") || name_str.contains('-') {
            continue;
        }
        let vendor_path = entry.path().join("device/vendor");
        let Ok(vendor) = std::fs::read_to_string(vendor_path) else {
            continue;
        };
        match vendor.trim().to_ascii_lowercase().as_str() {
            "0x10de" => {
                discrete = true;
                best_label = Some("NVIDIA".to_string());
            }
            "0x1002" => {
                // AMD can be discrete or APU; treat as strong Vulkan target.
                discrete = true;
                if best_label.is_none() {
                    best_label = Some("AMD".to_string());
                }
            }
            "0x8086" => {
                if best_label.is_none() {
                    best_label = Some("Intel".to_string());
                }
            }
            _ => {}
        }
    }
    (discrete, best_label)
}

// ── Paths & Model Storage ───────────────────────────────────────────────────

