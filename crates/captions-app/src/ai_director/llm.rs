use super::{
    ai_root_dir, apply_plan_to_project, find_llama_cli, generate_heuristic_plan,
    is_model_installed, model_path, AiDirectionRequest, AiDirectorEvent, AiDirectorPlan,
    HardwareInfo, VariationIntensity, BUNDLED_FAMILIES,
};
use captions_core::font;
use captions_core::project::{AiAccelMode, Project};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn run_ai_direction(
    mut project: Project,
    req: AiDirectionRequest,
    hw: HardwareInfo,
    cancel: Arc<AtomicBool>,
    mut emit: impl FnMut(AiDirectorEvent),
) {
    if project.cues.is_empty() {
        emit(AiDirectorEvent::Error(
            "Add or transcribe captions before using AI Direction.".to_string(),
        ));
        return;
    }

    if req.use_heuristic_only {
        emit(AiDirectorEvent::Progress(
            "Analyzing script in fast local mode...".to_string(),
        ));
        let plan = generate_heuristic_plan(&project, &req);
        let report = apply_plan_to_project(&mut project, &plan, &req, false, None);
        emit(AiDirectorEvent::Done { project, report });
        return;
    }

    let model = model_path(req.tier);
    if !is_model_installed(req.tier) {
        emit(AiDirectorEvent::Error(format!(
            "Model {} is not installed. Download it first in Preferences → AI & Automation.",
            req.tier.short_label()
        )));
        return;
    }

    let want_vulkan = hw.should_use_vulkan(req.accel);
    let cli = find_llama_cli(want_vulkan).or_else(|| find_llama_cli(!want_vulkan));
    let Some(cli_path) = cli else {
        emit(AiDirectorEvent::Error(
            "llama-cli runtime not found. Reinstall the model in Preferences → AI & Automation."
                .to_string(),
        ));
        return;
    };

    emit(AiDirectorEvent::Progress(format!(
        "Analyzing script with {}...",
        req.tier.short_label()
    )));

    let system_fonts = if req.allow_system_fonts {
        font::library()
            .families()
            .iter()
            .take(18)
            .cloned()
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    let (sys_prompt, user_prompt) = build_director_prompts(&project, &req, &system_fonts);

    let use_gpu = want_vulkan && cli_path.to_string_lossy().contains("bin-vulkan");
    let threads = hw.cpu_threads.clamp(1, 16);

    let llm_result = invoke_llama_cli(&cli_path, &model, &sys_prompt, &user_prompt, use_gpu, threads, &cancel)
        .or_else(|gpu_err| {
            if use_gpu && req.accel == AiAccelMode::Auto && !cancel.load(Ordering::Relaxed) {
                emit(AiDirectorEvent::Progress(
                    "GPU unavailable — falling back to CPU...".to_string(),
                ));
                invoke_llama_cli(&cli_path, &model, &sys_prompt, &user_prompt, false, threads, &cancel)
                    .map_err(|cpu_err| format!("{gpu_err}; CPU fallback: {cpu_err}"))
            } else {
                Err(gpu_err)
            }
        });

    if cancel.load(Ordering::Relaxed) {
        emit(AiDirectorEvent::Cancelled);
        return;
    }

    match llm_result {
        Ok(raw) => {
            emit(AiDirectorEvent::Progress("Validating and applying creative direction...".to_string()));
            if let Some(json_str) = extract_json_object(&raw) {
                if let Ok(mut plan) = serde_json::from_str::<AiDirectorPlan>(&json_str) {
                    // If the LLM returned an empty/minimal override list, enrich gently with heuristic cues/words
                    // so the user always gets rich 3-level styling.
                    let heuristic = generate_heuristic_plan(&project, &req);
                    if plan.cue_overrides.is_empty() {
                        plan.cue_overrides = heuristic.cue_overrides;
                    }
                    if plan.word_overrides.is_empty() {
                        plan.word_overrides = heuristic.word_overrides;
                    }
                    if plan.global.template.is_none() {
                        plan.global.template = heuristic.global.template;
                    }
                    let report = apply_plan_to_project(&mut project, &plan, &req, true, None);
                    emit(AiDirectorEvent::Done { project, report });
                    return;
                }
            }
            // Graceful fallback to heuristic if LLM output was truncated/malformed
            let plan = generate_heuristic_plan(&project, &req);
            let report = apply_plan_to_project(
                &mut project,
                &plan,
                &req,
                false,
                Some("Incomplete model output; direction completed by the local heuristic engine.".to_string()),
            );
            emit(AiDirectorEvent::Done { project, report });
        }
        Err(err) => {
            emit(AiDirectorEvent::Error(format!(
                "Error running local AI: {err}"
            )));
        }
    }
}

fn invoke_llama_cli(
    cli_path: &Path,
    model_path: &Path,
    sys_prompt: &str,
    user_prompt: &str,
    use_gpu: bool,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let pid = std::process::id();
    let sys_file = ai_root_dir().join(format!("sys-prompt-{pid}.txt"));
    let user_file = ai_root_dir().join(format!("user-prompt-{pid}.txt"));
    std::fs::write(&sys_file, sys_prompt).map_err(|e| format!("Error writing system prompt: {e}"))?;
    std::fs::write(&user_file, user_prompt).map_err(|e| format!("Error writing prompt: {e}"))?;

    let bin_dir = cli_path.parent().unwrap_or_else(|| Path::new("."));
    let existing_ld = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
    let ld_path = if existing_ld.is_empty() {
        bin_dir.display().to_string()
    } else {
        format!("{}:{}", bin_dir.display(), existing_ld)
    };

    let ngl = if use_gpu { "99" } else { "0" };
    let mut child = Command::new(cli_path)
        .env("LD_LIBRARY_PATH", ld_path)
        .args([
            "-m",
            &model_path.display().to_string(),
            "-sysf",
            &sys_file.display().to_string(),
            "-f",
            &user_file.display().to_string(),
            "-ngl",
            ngl,
            "-t",
            &threads.to_string(),
            "-c",
            "4096",
            "-n",
            "1400",
            "--temp",
            "0.45",
            "--top-p",
            "0.9",
            "--no-display-prompt",
            "--single-turn",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start llama-cli: {e}"))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let out_handle = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut p) = stdout_pipe {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let err_handle = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut p) = stderr_pipe {
            let _ = p.read_to_string(&mut s);
        }
        s
    });

    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&sys_file);
            let _ = std::fs::remove_file(&user_file);
            return Err("Cancelled by user".to_string());
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(80)),
            Err(e) => {
                let _ = std::fs::remove_file(&sys_file);
                let _ = std::fs::remove_file(&user_file);
                return Err(e.to_string());
            }
        }
    };

    let _ = std::fs::remove_file(&sys_file);
    let _ = std::fs::remove_file(&user_file);
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();

    if !status.success() && stdout.trim().is_empty() {
        let tail = stderr
            .lines()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(if tail.is_empty() {
            format!("llama-cli exited with status {status}")
        } else {
            tail
        });
    }
    Ok(stdout)
}

pub fn build_director_prompts(
    project: &Project,
    req: &AiDirectionRequest,
    extra_fonts: &[String],
) -> (String, String) {
    let mut fonts: Vec<&str> = BUNDLED_FAMILIES.to_vec();
    for f in extra_fonts {
        fonts.push(f.as_str());
    }
    let fonts_list = fonts.join(", ");

    let mut script_lines = String::new();
    for (ci, cue) in project.cues.iter().take(48).enumerate() {
        let words: Vec<String> = cue
            .text
            .split_whitespace()
            .enumerate()
            .map(|(wi, w)| format!("{wi}:{w}"))
            .collect();
        script_lines.push_str(&format!("[{ci}] {}\n", words.join(" ")));
    }

    let intensity_note = match req.intensity {
        VariationIntensity::Subtle => "Subtle: highlight 1-2 key cues and a few essential words.",
        VariationIntensity::Balanced => "Balanced: highlight 20-35% of the most important cues and 1-2 impact words in those cues.",
        VariationIntensity::Bold => "Bold: high contrast between normal cues and hooks/climaxes, with mixed typography and strong keyword emphasis.",
    };

    let user_extra = if req.user_prompt.trim().is_empty() {
        String::new()
    } else {
        format!("\nExtra user instruction: {}\n", req.user_prompt.trim())
    };

    let sys_prompt = format!(
        r##"You are a Motion Design Director specializing in kinetic captions for short-form and editorial videos.
Reply ONLY with a single valid JSON object, with no markdown and no text outside the JSON.

Available templates (use these exact IDs):
- Base/rhythm: karaoke_pop, word_stagger, dark_pill_caption, mask_rise, slide_bottom_blur, reveal
- Editorial/mixed: editorial_serif_mix, viral_mix, saas_rack_focus, tracking_expand, split_tier_headline
- Highlight/impact: zoom_punch, marker_highlight, selection_box, torn_paper, duo_invert, spotlight_sweep, numbered_badge, corner_crosshair, stacked_echo, outline_to_fill, number_count_up

Valid curves: Linear, Ease Out, Expo Out, Snappy, Punch, Overshoot, Elastic Pop, Anticipation, Soft Spring, Decelerate.
Valid text cases: normal, capitalize, upper, lower.
Allowed fonts: {fonts_list}.

Coherence rules:
1. Define 1 harmonic palette (base_hex, accent_hex, secondary_hex, stroke_hex).
2. Define the global style (template, font, secondary_font, size 72-128, weight 400-900, curve, pos_y 0.50-0.82).
3. Choose key cues (hook, twist, numbers, CTA) for cue_overrides with a distinct yet harmonic template.
4. Choose impact words inside cues for word_overrides (accent color, weight/italic/uppercase, scale 1.1-1.35, contrasting font and/or curve).

Required JSON format:
{{
  "summary": "Short summary of the creative direction",
  "palette": {{"base_hex": "#FFFFFF", "accent_hex": "#FFE047", "secondary_hex": "#60A5FA", "stroke_hex": "#0B0D12"}},
  "global": {{"template": "karaoke_pop", "font": "Poppins", "secondary_font": "Playfair Display", "size": 96, "weight": 800, "text_case": "normal", "curve": "Snappy", "pos_y": 0.72, "stroke_width": 4.0, "shadow_blur": 8.0}},
  "cue_overrides": [{{"cue_index": 0, "role": "hook", "template": "zoom_punch", "font": "Anton", "color_hex": "#FFE047", "size_scale": 1.18, "weight": 900, "italic": false, "text_case": "upper", "pos_y": 0.56, "curve": "Elastic Pop"}}],
  "word_overrides": [{{"cue_index": 1, "word_index": 2, "font": "Playfair Display", "color_hex": "#FFE047", "scale": 1.22, "weight": 800, "italic": true, "text_case": "upper", "curve": "Overshoot"}}]
}}"##
    );

    let user_prompt = format!(
        "Direction: {} — {}\nIntensity: {intensity_note}{user_extra}\nScript (format [cue_index] word_index:word):\n{script_lines}\nGenerate the creative direction JSON object now.",
        req.preset.label(),
        req.preset.prompt_hint(),
    );

    (sys_prompt, user_prompt)
}

pub fn extract_json_object(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let start = raw.find('{')?;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    for (i, &b) in bytes.iter().enumerate().skip(start) {
        let ch = b as char;
        if in_str {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(raw[start..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

// ── Heuristic Creative Director (Instant, Zero-Download Fallback) ───────────

