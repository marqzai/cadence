use super::download::parse_curl_percent;
use super::*;
use captions_core::project::{AiModelTier, Cue, CueWord, Project, WordStyleOverride};
use captions_core::templates;

fn cw(word: &str, start: f32, end: f32) -> CueWord {
    CueWord {
        word: word.into(),
        start,
        end,
        emphasis: false,
        style: WordStyleOverride::default(),
        full_style: None,
    }
}

fn sample_timed_project() -> Project {
    let mut p = Project::default();
    p.cues.clear();
    p.cues.push(Cue {
        id: 1,
        start: 0.0,
        end: 2.0,
        text: "This secret boosts sales 300%!".to_string(),
        words: vec![
            cw("This", 0.0, 0.3),
            cw("secret", 0.3, 0.7),
            cw("boosts", 0.7, 1.0),
            cw("sales", 1.0, 1.35),
            cw("300%!", 1.35, 2.0),
        ],
        template: None,
        style: None,
    });
    p.cues.push(Cue {
        id: 2,
        start: 2.1,
        end: 4.0,
        text: "Click now to start today".to_string(),
        words: vec![
            cw("Click", 0.0, 0.35),
            cw("now", 0.35, 0.75),
            cw("to", 0.75, 1.0),
            cw("start", 1.0, 1.45),
            cw("today", 1.45, 1.9),
        ],
        template: None,
        style: None,
    });
    p
}

#[test]
fn extract_json_handles_markdown_fences_and_noise() {
    let raw = "Sure! Here is the plan:\n```json\n{\"summary\": \"ok\", \"global\": {\"template\": \"viral_mix\"}}\n```\nDone.";
    let json = extract_json_object(raw).expect("should extract");
    let plan: AiDirectorPlan = serde_json::from_str(&json).expect("valid json");
    assert_eq!(plan.summary.as_deref(), Some("ok"));
    assert_eq!(plan.global.template.as_deref(), Some("viral_mix"));
}

#[test]
fn parse_curl_percent_extracts_fraction() {
    assert!((parse_curl_percent("###### 42.5%").unwrap() - 0.425).abs() < 1e-4);
    assert!((parse_curl_percent("100,0%").unwrap() - 1.0).abs() < 1e-4);
    assert!(parse_curl_percent("curl: (6) Could not resolve host").is_none());
}

#[test]
fn heuristic_plan_styles_global_cues_words_and_preserves_word_timings() {
    let mut p = sample_timed_project();
    let orig_words: Vec<String> = p
        .cues
        .iter()
        .flat_map(|c| c.words.iter().map(|w| w.word.clone()))
        .collect();

    let req = AiDirectionRequest {
        preset: DirectionPreset::Viral,
        intensity: VariationIntensity::Bold,
        regroup_cues: true,
        ..Default::default()
    };
    let plan = generate_heuristic_plan(&p, &req);
    let report = apply_plan_to_project(&mut p, &plan, &req, false, None);

    assert!(report.cues_styled >= 1);
    assert!(report.words_styled >= 1);
    assert!(templates::find(&p.template).is_some());

    // Every original word must still exist in exact order after regrouping
    let new_words: Vec<String> = p
        .cues
        .iter()
        .flat_map(|c| c.words.iter().map(|w| w.word.clone()))
        .collect();
    assert_eq!(new_words, orig_words);
    for cue in &p.cues {
        assert!(cue.end > cue.start);
        assert!(!cue.words.is_empty());
    }
}

#[test]
fn invalid_template_and_font_fall_back_safely() {
    let mut p = sample_timed_project();
    let plan = AiDirectorPlan {
        global: AiGlobalPlan {
            template: Some("nao_existe_123".into()),
            font: Some("FonteInexistenteXYZ".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let req = AiDirectionRequest {
        regroup_cues: false,
        allow_system_fonts: false,
        ..Default::default()
    };
    apply_plan_to_project(&mut p, &plan, &req, true, None);
    assert_eq!(p.template, "karaoke_pop");
    assert_eq!(p.style.font_family, "Poppins");
}

#[test]
fn hardware_recommendation_adapts_to_ram_and_gpu() {
    let weak = HardwareInfo {
        ram_gb: 6.0,
        cpu_threads: 4,
        has_vulkan: false,
        has_discrete_gpu: false,
        gpu_label: None,
    };
    assert_eq!(weak.recommended_tier(), AiModelTier::Light);

    let mid = HardwareInfo {
        ram_gb: 12.0,
        cpu_threads: 8,
        has_vulkan: false,
        has_discrete_gpu: false,
        gpu_label: None,
    };
    assert_eq!(mid.recommended_tier(), AiModelTier::Balanced);

    let strong = HardwareInfo {
        ram_gb: 32.0,
        cpu_threads: 16,
        has_vulkan: true,
        has_discrete_gpu: true,
        gpu_label: Some("AMD".into()),
    };
    assert_eq!(strong.recommended_tier(), AiModelTier::Accurate);
}
