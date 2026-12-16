use super::{
    AiCueOverridePlan, AiDirectionRequest, AiDirectorPlan, AiGlobalPlan, AiPalette,
    AiRegroupRange, AiWordOverridePlan, DirectionPreset, VariationIntensity,
};
use captions_core::project::{Cue, CueWord, Project};
use std::collections::HashSet;

pub fn generate_heuristic_plan(project: &Project, req: &AiDirectionRequest) -> AiDirectorPlan {
    let resolved_preset = match req.preset {
        DirectionPreset::Auto => infer_preset_from_script(project, &req.user_prompt),
        other => other,
    };

    let (base_hex, accent_hex, secondary_hex, stroke_hex, global_tpl, font_main, font_alt, global_curve, pos_y, global_size, global_weight) =
        match resolved_preset {
            DirectionPreset::Viral => (
                "#FFFFFF",
                "#FFE047",
                "#38BDF8",
                "#0A0C12",
                "karaoke_pop",
                "Poppins",
                "Anton",
                "Elastic Pop",
                0.72,
                104.0,
                800,
            ),
            DirectionPreset::Editorial => (
                "#F8FAFC",
                "#F5C97B",
                "#CBD5E1",
                "#0E1117",
                "editorial_serif_mix",
                "Poppins",
                "Playfair Display",
                "Expo Out",
                0.68,
                94.0,
                600,
            ),
            DirectionPreset::HookImpact => (
                "#FFFFFF",
                "#FF5A36",
                "#FDE047",
                "#090A0F",
                "viral_mix",
                "Oswald",
                "Anton",
                "Punch",
                0.64,
                110.0,
                900,
            ),
            DirectionPreset::Minimal => (
                "#F8FAFC",
                "#60A5FA",
                "#E2E8F0",
                "#0B0E14",
                "dark_pill_caption",
                "Poppins",
                "Poppins",
                "Ease Out",
                0.78,
                84.0,
                600,
            ),
            DirectionPreset::Auto => unreachable!(),
        };

    // Optional cue regrouping if word-level timing exists
    let regroup = if req.regroup_cues && project_has_word_timings(project) {
        build_rhythmic_regroup(project, req.intensity)
    } else {
        Vec::new()
    };

    // Build virtual cue text list (post-regroup if regrouping, else current cues)
    let cue_texts: Vec<String> = if !regroup.is_empty() {
        let flat: Vec<String> = project
            .cues
            .iter()
            .flat_map(|c| c.words.iter().map(|w| w.word.clone()))
            .collect();
        regroup
            .iter()
            .filter_map(|r| {
                let end = r.word_end.min(flat.len());
                if r.word_start < end {
                    Some(flat[r.word_start..end].join(" "))
                } else {
                    None
                }
            })
            .collect()
    } else {
        project.cues.iter().map(|c| c.text.clone()).collect()
    };

    let total = cue_texts.len();
    let max_cue_overrides = match req.intensity {
        VariationIntensity::Subtle => (total / 4).clamp(1, 3),
        VariationIntensity::Balanced => (total / 3).clamp(1, 6),
        VariationIntensity::Bold => (total / 2).clamp(2, 10),
    };

    let highlight_templates: &[&str] = match resolved_preset {
        DirectionPreset::Viral => &["zoom_punch", "marker_highlight", "torn_paper", "selection_box"],
        DirectionPreset::Editorial => &["saas_rack_focus", "split_tier_headline", "spotlight_sweep", "tracking_expand"],
        DirectionPreset::HookImpact => &["duo_invert", "zoom_punch", "stacked_echo", "corner_crosshair"],
        DirectionPreset::Minimal => &["mask_rise", "spotlight_sweep", "reveal", "tracking_expand"],
        DirectionPreset::Auto => &["zoom_punch"],
    };

    // Score each cue to pick the most impactful ones
    let mut scored: Vec<(usize, f32, &'static str)> = cue_texts
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let (score, role) = score_cue(i, total, text);
            (i, score, role)
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));

    let mut chosen_cues = HashSet::new();
    let mut cue_overrides = Vec::new();
    for (rank, (ci, score, role)) in scored.into_iter().enumerate() {
        if cue_overrides.len() >= max_cue_overrides || score < 1.2 {
            break;
        }
        chosen_cues.insert(ci);
        let has_number = cue_texts[ci].chars().any(|c| c.is_ascii_digit());
        let tpl = if has_number && cue_texts[ci].split_whitespace().count() <= 4 {
            "numbered_badge"
        } else {
            highlight_templates[rank % highlight_templates.len()]
        };
        let is_hook_or_cta = role == "gancho" || role == "cta";
        let size_scale = match req.intensity {
            VariationIntensity::Subtle => 1.08,
            VariationIntensity::Balanced => if is_hook_or_cta { 1.18 } else { 1.12 },
            VariationIntensity::Bold => if is_hook_or_cta { 1.26 } else { 1.16 },
        };
        let curve = if role == "gancho" {
            "Elastic Pop"
        } else if resolved_preset == DirectionPreset::Editorial {
            "Expo Out"
        } else {
            "Overshoot"
        };
        cue_overrides.push(AiCueOverridePlan {
            cue_index: ci,
            role: Some(role.to_string()),
            template: Some(tpl.to_string()),
            font: Some(if resolved_preset == DirectionPreset::Minimal {
                font_main.to_string()
            } else {
                font_alt.to_string()
            }),
            color_hex: Some(if rank % 2 == 0 {
                accent_hex.to_string()
            } else {
                base_hex.to_string()
            }),
            gradient_to_hex: if rank % 2 == 0 && resolved_preset != DirectionPreset::Minimal {
                Some(secondary_hex.to_string())
            } else {
                None
            },
            size_scale: Some(size_scale),
            weight: Some(if resolved_preset == DirectionPreset::Editorial { 700 } else { 900 }),
            italic: Some(resolved_preset == DirectionPreset::Editorial && rank % 2 == 1),
            text_case: Some(if is_hook_or_cta && resolved_preset != DirectionPreset::Editorial {
                "upper".to_string()
            } else {
                "normal".to_string()
            }),
            pos_y: Some(if is_hook_or_cta { 0.56 } else { pos_y - 0.04 }),
            curve: Some(curve.to_string()),
            stroke_width: Some(if resolved_preset == DirectionPreset::Minimal { 2.0 } else { 4.5 }),
        });
    }

    // Pick impactful words across cues
    let mut word_overrides = Vec::new();
    let max_words_per_cue = match req.intensity {
        VariationIntensity::Subtle => 1,
        VariationIntensity::Balanced => 1,
        VariationIntensity::Bold => 2,
    };
    for (ci, text) in cue_texts.iter().enumerate() {
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.len() < 2 {
            continue;
        }
        let mut word_scores: Vec<(usize, f32)> = words
            .iter()
            .enumerate()
            .map(|(wi, w)| (wi, score_word(w)))
            .filter(|&(_, sc)| sc >= 1.5)
            .collect();
        word_scores.sort_by(|a, b| b.1.total_cmp(&a.1));

        for (k, (wi, _)) in word_scores.into_iter().take(max_words_per_cue).enumerate() {
            let is_editorial = resolved_preset == DirectionPreset::Editorial;
            let use_secondary = k % 2 == 1;
            word_overrides.push(AiWordOverridePlan {
                cue_index: ci,
                word_index: wi,
                template: if req.intensity == VariationIntensity::Bold && !chosen_cues.contains(&ci) && k == 0 {
                    Some("zoom_punch".to_string())
                } else {
                    None
                },
                font: Some(font_alt.to_string()),
                color_hex: Some(if use_secondary {
                    secondary_hex.to_string()
                } else {
                    accent_hex.to_string()
                }),
                gradient_to_hex: None,
                scale: Some(match req.intensity {
                    VariationIntensity::Subtle => 1.10,
                    VariationIntensity::Balanced => 1.18,
                    VariationIntensity::Bold => 1.26,
                }),
                weight: Some(if is_editorial { 700 } else { 900 }),
                italic: Some(is_editorial),
                text_case: Some(if !is_editorial && words[wi].chars().count() <= 10 {
                    "upper".to_string()
                } else {
                    "normal".to_string()
                }),
                curve: Some(if is_editorial {
                    "Expo Out".to_string()
                } else {
                    "Overshoot".to_string()
                }),
            });
        }
    }

    AiDirectorPlan {
        summary: Some(format!(
            "{} ({}) direction applied: {} highlighted cues and {} emphasized words.",
            resolved_preset.label(),
            req.intensity.label(),
            cue_overrides.len(),
            word_overrides.len()
        )),
        palette: AiPalette {
            base_hex: Some(base_hex.to_string()),
            accent_hex: Some(accent_hex.to_string()),
            secondary_hex: Some(secondary_hex.to_string()),
            stroke_hex: Some(stroke_hex.to_string()),
        },
        global: AiGlobalPlan {
            template: Some(global_tpl.to_string()),
            font: Some(font_main.to_string()),
            secondary_font: Some(font_alt.to_string()),
            size: Some(global_size),
            weight: Some(global_weight),
            text_case: Some("normal".to_string()),
            curve: Some(global_curve.to_string()),
            pos_y: Some(pos_y),
            stroke_width: Some(if resolved_preset == DirectionPreset::Minimal { 2.0 } else { 3.5 }),
            shadow_blur: Some(10.0),
        },
        regroup,
        cue_overrides,
        word_overrides,
    }
}

fn infer_preset_from_script(project: &Project, user_prompt: &str) -> DirectionPreset {
    let prompt_low = user_prompt.to_ascii_lowercase();
    if prompt_low.contains("minimal") || prompt_low.contains("limpo") || prompt_low.contains("clean")
    {
        return DirectionPreset::Minimal;
    }
    if prompt_low.contains("editorial") || prompt_low.contains("serif") || prompt_low.contains("sofistic")
    {
        return DirectionPreset::Editorial;
    }
    if prompt_low.contains("impacto") || prompt_low.contains("gancho") || prompt_low.contains("agress")
    {
        return DirectionPreset::HookImpact;
    }
    if prompt_low.contains("viral") || prompt_low.contains("dinamic") || prompt_low.contains("dinâmic")
    {
        return DirectionPreset::Viral;
    }

    let full: String = project
        .cues
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let exclam = full.matches('!').count();
    let digits = full.chars().filter(|c| c.is_ascii_digit()).count();
    let avg_words = if project.cues.is_empty() {
        0.0
    } else {
        full.split_whitespace().count() as f32 / project.cues.len() as f32
    };

    if exclam >= 2 || digits >= 3 {
        DirectionPreset::Viral
    } else if avg_words >= 6.5 {
        DirectionPreset::Editorial
    } else {
        DirectionPreset::HookImpact
    }
}

fn score_cue(index: usize, total: usize, text: &str) -> (f32, &'static str) {
    let mut score = 0.0f32;
    let mut role = "destaque";
    if index == 0 {
        score += 3.0;
        role = "gancho";
    }
    if total >= 3 && index == total - 1 {
        score += 1.8;
        role = "cta";
    }
    if text.contains('?') || text.contains('!') {
        score += 1.6;
    }
    if text.chars().any(|c| c.is_ascii_digit()) || text.contains('%') || text.contains("R$") {
        score += 1.8;
        role = "estatistica";
    }
    let wc = text.split_whitespace().count();
    if (1..=3).contains(&wc) {
        score += 1.2;
    }
    let low = text.to_lowercase();
    for kw in [
        "segredo", "erro", "nunca", "sempre", "melhor", "pior", "agora", "hoje", "incrível",
        "atenção", "importante", "resultado", "dinheiro", "tempo", "clique", "siga", "comente",
        "secret", "never", "always", "best", "worst", "now", "today", "important", "result",
    ] {
        if low.contains(kw) {
            score += 1.2;
            break;
        }
    }
    (score, role)
}

fn score_word(word: &str) -> f32 {
    let clean: String = word
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '%' || *c == '$')
        .collect();
    if clean.is_empty() {
        return 0.0;
    }
    let low = clean.to_lowercase();
    const STOPWORDS: &[&str] = &[
        "a", "o", "as", "os", "um", "uma", "uns", "umas", "de", "do", "da", "dos", "das", "em",
        "no", "na", "nos", "nas", "por", "para", "pra", "com", "sem", "que", "e", "ou", "mas",
        "se", "eu", "tu", "ele", "ela", "nós", "você", "vocês", "eles", "elas", "meu", "minha",
        "seu", "sua", "isso", "isto", "esse", "essa", "aqui", "ali", "lá", "mais", "muito", "já",
        "vai", "vou", "são", "ser", "está", "tem", "ter", "como", "quando", "onde", "porque",
        "the", "and", "for", "that", "this", "with", "you", "your", "are", "was", "were", "have",
        "has", "from", "into", "about", "just", "very", "not", "but", "all", "can", "will",
    ];
    if STOPWORDS.contains(&low.as_str()) {
        return 0.0;
    }
    let mut s = 0.8f32;
    if clean.chars().any(|c| c.is_ascii_digit()) || clean.contains('%') || clean.contains('$') {
        s += 2.2;
    }
    if word.ends_with('!') || word.ends_with('?') {
        s += 1.2;
    }
    let len = clean.chars().count();
    if len >= 7 {
        s += 1.1;
    } else if len >= 5 {
        s += 0.6;
    }
    if clean.len() >= 3 && clean.chars().all(|c| !c.is_lowercase()) {
        s += 1.0;
    }
    s
}

pub(super) fn project_has_word_timings(project: &Project) -> bool {
    project.cues.iter().any(|c| !c.words.is_empty())
        && project.cues.iter().all(|c| !c.words.is_empty())
}

fn build_rhythmic_regroup(project: &Project, intensity: VariationIntensity) -> Vec<AiRegroupRange> {
    let flat: Vec<(&Cue, &CueWord)> = project
        .cues
        .iter()
        .flat_map(|c| c.words.iter().map(move |w| (c, w)))
        .collect();
    if flat.len() < 4 {
        return Vec::new();
    }

    let max_per_cue = match intensity {
        VariationIntensity::Subtle => 5,
        VariationIntensity::Balanced => 4,
        VariationIntensity::Bold => 3,
    };

    let mut ranges = Vec::new();
    let mut start = 0usize;
    let n = flat.len();

    while start < n {
        // Isolate a single punch word if bold/balanced and it has a high score (number / exclamation)
        let w_score = score_word(&flat[start].1.word);
        if intensity != VariationIntensity::Subtle && w_score >= 2.8 && start > 0 {
            ranges.push(AiRegroupRange {
                word_start: start,
                word_end: start + 1,
            });
            start += 1;
            continue;
        }

        let mut end = (start + 1).min(n);
        while end < n && (end - start) < max_per_cue {
            let prev = flat[end - 1];
            let curr = flat[end];
            let prev_abs_end = prev.0.start + prev.1.end as f64;
            let curr_abs_start = curr.0.start + curr.1.start as f64;
            let gap = curr_abs_start - prev_abs_end;
            let prev_punct = prev.1.word.ends_with('.')
                || prev.1.word.ends_with('!')
                || prev.1.word.ends_with('?')
                || prev.1.word.ends_with(',');
            if gap > 0.42 || prev_punct {
                break;
            }
            // Stop before an isolated punch word
            if intensity != VariationIntensity::Subtle && score_word(&curr.1.word) >= 2.8 && (end - start) >= 2 {
                break;
            }
            end += 1;
        }
        ranges.push(AiRegroupRange {
            word_start: start,
            word_end: end,
        });
        start = end;
    }

    // Only regroup if it actually changes the structure
    if ranges.len() == project.cues.len() {
        let same = ranges
            .iter()
            .zip(project.cues.iter())
            .all(|(r, c)| r.word_end - r.word_start == c.words.len());
        if same {
            return Vec::new();
        }
    }
    ranges
}

// ── Validated Application to Project ────────────────────────────────────────

