use super::state::*;
use cadence::components::{
    curve_picker_widget, filter_chip, glass_dropdown,
    glass_text_field, icon_button, paint_icon, scrub_label_f32,
    scrub_label_int, segmented_control, tactile_button, toggle_switch, ButtonTone, Icon, ToastKind,
};
use cadence::glass::{glass_card, paint_surface, GlassSpec};
use cadence::i18n::{fmt1, fmt2, tr, tr_dyn};
use cadence::theme::{
    font_body_bold, font_caption,
    font_section, Theme, RADIUS_CAPSULE, RADIUS_CARD, SPACE_MD, SPACE_SM, SPACE_XS,
};
use cadence::ui_state::srt_draft_dirty;
use captions_core::font;
use captions_core::project::WordStyleOverride;
use captions_core::style::{
    Align, AnimGranularity, Fill, ParamKind, ParamValue, ShadowStyle, StrokeOrigin,
    StrokeStyle, TextCase,
};
use eframe::egui::{
    self, Align2, CornerRadius, Margin, Pos2, Sense, Stroke, Vec2,
};

impl App {
    pub(super) fn right_inspector(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let lang = self.cfg.language;
        segmented_control(
            ui,
            theme,
            &mut self.motion,
            "inspector_tab_seg",
            &mut self.inspector_tab,
            &[
                (InspectorTab::Style, tr(lang, "Style")),
                (InspectorTab::Transcribe, tr(lang, "Transcription")),
                (InspectorTab::Presets, tr(lang, "Presets")),
            ],
            true,
        );
        ui.add_space(SPACE_SM);

        let panel_w = ui.available_width();
        egui::ScrollArea::vertical()
            .id_salt("inspector_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Reserve space for the vertical scrollbar so cards never clip on the right edge
                let card_w = (panel_w - 14.0).max(250.0);
                ui.set_min_width(card_w);
                ui.set_max_width(card_w);
                let inner_w = (card_w - SPACE_MD * 2.0).max(200.0);
                // Column 1 ~104px + gap 8px + DragValue ~54px -> remaining width goes cleanly to Slider
                ui.spacing_mut().slider_width = (inner_w - 178.0).clamp(56.0, 130.0);
                match self.inspector_tab {
                    InspectorTab::Style => self.style_inspector(ui, theme),
                    InspectorTab::Transcribe => self.transcribe_inspector(ui, theme),
                    InspectorTab::Presets => self.presets_inspector(ui, theme),
                }
            });
    }


    pub(super) fn word_style_card(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let Some(cue_id) = self.selected_cue else { return };
        let Some(word_idx) = self.selected_word else { return };
        let p = theme.palette;
        let lang = self.cfg.language;

        let Some(cue) = self.project.cues.iter_mut().find(|c| c.id == cue_id) else {
            self.selected_word = None;
            return;
        };
        let cue_dur = cue.duration() as f32;
        if word_idx >= cue.words.len() {
            self.selected_word = None;
            return;
        }

        let mut close_word = false;
        let word_name = cue.words[word_idx].word.clone();
        glass_card(ui, theme, SPACE_MD, Some(p.accent_rose), |ui| {
            let hdr_w = ui.available_width();
            ui.horizontal(|ui| {
                let title_w = (hdr_w - 110.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 26.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon(ui.painter(), ir.center(), 13.0, Icon::Sparkles, p.accent_rose);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(fmt2(lang, "Word #{0} · \"{1}\"", word_idx + 1, &word_name))
                                    .font(font_section())
                                    .color(p.text_primary),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, theme, &mut self.motion, "close_word_ed", Icon::Close, tr(lang, "Close word editor"), false, 24.0).clicked() {
                        close_word = true;
                    }
                    if tactile_button(ui, theme, &mut self.motion, "reset_word_ed", tr(lang, "Clear"), None, ButtonTone::Ghost, true).clicked() {
                        cue.words[word_idx].emphasis = false;
                        cue.words[word_idx].style = WordStyleOverride::default();
                        cue.words[word_idx].full_style = None;
                    }
                });
            });
            ui.add_space(SPACE_XS);
            ui.label(
                egui::RichText::new(tr(
                    lang,
                    "All settings below (template, font, color, stroke, shadow, position, and curves) apply only to this word.",
                ))
                .font(font_caption())
                .color(p.text_tertiary),
            );
            ui.add_space(SPACE_XS);

            let w = &mut cue.words[word_idx];

            // Word-specific timing, emphasis, line break, and rotation
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(SPACE_SM, SPACE_XS);
                ui.label(egui::RichText::new(tr(lang, "Emphasis (★)")).font(font_caption()).color(p.text_secondary));
                toggle_switch(ui, theme, &mut self.motion, ("w_emp", cue_id, word_idx), &mut w.emphasis);
                ui.label(egui::RichText::new(tr(lang, "New line")).font(font_caption()).color(p.text_secondary));
                toggle_switch(ui, theme, &mut self.motion, ("w_brk", cue_id, word_idx), &mut w.style.break_before);
            });
            ui.add_space(SPACE_XS);

            egui::Grid::new(("word_num_grid", cue_id, word_idx)).num_columns(2).spacing([SPACE_SM, SPACE_XS]).show(ui, |ui| {
                let mut rot = w.style.rot_deg.unwrap_or(0.0);
                let rot_lbl = scrub_label_f32(ui, theme, tr(lang, "Rotation"), &mut rot, -180.0..=180.0, 0.25, Some(0.0));
                let rot_sl = ui.add(egui::DragValue::new(&mut rot).speed(0.25).suffix("°").max_decimals(1)).changed();
                if rot_lbl || rot_sl {
                    w.style.rot_deg = if rot.abs() < 0.05 { None } else { Some(rot) };
                }
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Start (s)"), &mut w.start, 0.0..=cue_dur, 0.01, None);
                ui.add(egui::DragValue::new(&mut w.start).range(0.0..=cue_dur).speed(0.02).suffix(" s").max_decimals(2));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "End (s)"), &mut w.end, 0.05..=cue_dur, 0.01, None);
                ui.add(egui::DragValue::new(&mut w.end).range(0.05..=cue_dur).speed(0.02).suffix(" s").max_decimals(2));
                if w.end <= w.start {
                    w.end = (w.start + 0.08).min(cue_dur);
                }
                ui.end_row();
            });
        });

        if close_word {
            self.selected_word = None;
        }
        ui.add_space(SPACE_SM);
    }

    pub(super) fn style_inspector(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        self.word_style_card(ui, theme);
        let p = theme.palette;
        let lang = self.cfg.language;
        let (def, mut style) = self.editing_style();
        let previous = style.clone();

        // Card 1: Template-specific parameters (highlighted with subtle accent rim)
        let specs = (def.params)();
        if !specs.is_empty() {
            glass_card(ui, theme, SPACE_MD, Some(p.accent), |ui| {
                let inner_w = ui.available_width();
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_icon(ui.painter(), ir.center(), 13.0, Icon::Sliders, p.accent);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(fmt1(lang, "Parameters · {0}", def.name))
                                .font(font_section())
                                .color(p.text_primary),
                        )
                        .truncate(),
                    );
                });
                ui.add_space(SPACE_XS);
                // Render Choice params full-width above the 2-col grid so long labels/options never overflow!
                for spec in &specs {
                    if let ParamKind::Choice(opts) = &spec.kind {
                        let cur = style.params.entry(spec.key.clone()).or_insert(spec.default.clone());
                        if let ParamValue::Choice(c) = cur {
                            ui.label(egui::RichText::new(tr_dyn(lang, &spec.label)).font(font_caption()).color(p.text_secondary));
                            let choice_opts: Vec<(String, String)> = opts.iter().map(|o| (o.clone(), tr_dyn(lang, o))).collect();
                            let current_txt = tr_dyn(lang, c);
                            glass_dropdown(
                                ui,
                                theme,
                                &mut self.motion,
                                ("param_choice", &spec.key),
                                c,
                                &current_txt,
                                &choice_opts,
                                inner_w,
                            );
                            ui.add_space(SPACE_XS);
                        }
                    }
                }
                let has_grid_params = specs.iter().any(|sp| !matches!(sp.kind, ParamKind::Choice(_)));
                if has_grid_params {
                    let lbl_max = (inner_w * 0.42).clamp(88.0, 118.0);
                    egui::Grid::new("tpl_params_grid")
                        .num_columns(2)
                        .max_col_width(inner_w - lbl_max)
                        .spacing([SPACE_SM, SPACE_SM])
                        .show(ui, |ui| {
                            for spec in &specs {
                                if matches!(spec.kind, ParamKind::Choice(_)) {
                                    continue;
                                }
                                let spec_lbl = tr_dyn(lang, &spec.label);
                                let cur = style.params.entry(spec.key.clone()).or_insert(spec.default.clone());
                                match (&spec.kind, cur) {
                                    (ParamKind::Float { min, max }, ParamValue::Float(v)) => {
                                        let def_v = match spec.default {
                                            ParamValue::Float(d) => Some(d),
                                            _ => None,
                                        };
                                        let spd = ((*max - *min) / 200.0).max(0.002);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(lbl_max, 20.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                scrub_label_f32(ui, theme, &spec_lbl, v, *min..=*max, spd, def_v);
                                            },
                                        );
                                        ui.add(egui::Slider::new(v, *min..=*max));
                                    }
                                    (ParamKind::Bool, ParamValue::Bool(b)) => {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&spec_lbl).font(font_caption()).color(p.text_secondary),
                                            )
                                            .truncate(),
                                        );
                                        toggle_switch(ui, theme, &mut self.motion, ("param_b", &spec.key), b);
                                    }
                                    (ParamKind::Color, ParamValue::Color(c)) => {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&spec_lbl).font(font_caption()).color(p.text_secondary),
                                            )
                                            .truncate(),
                                        );
                                        color_edit(ui, c);
                                    }
                                    _ => {
                                        ui.label(egui::RichText::new(&spec_lbl).font(font_caption()).color(p.text_secondary));
                                        ui.label("?");
                                    }
                                }
                                ui.end_row();
                            }
                        });
                }
            });
            ui.add_space(SPACE_SM);
        }

        // Card 2: Typography (all system + OFL fonts, weight, style, capitalization, size, spacing, line height)
        glass_card(ui, theme, SPACE_MD, None, |ui| {
            let inner_w = ui.available_width();
            ui.label(egui::RichText::new(tr(lang, "Typography")).font(font_section()).color(p.text_primary));
            ui.add_space(SPACE_XS);

            // Font Picker row (all system fonts + bundled OFL with live search)
            if tactile_button(
                ui,
                theme,
                &mut self.motion,
                "btn_font_pick",
                &style.font_family,
                Some(Icon::ChevronDown),
                ButtonTone::Secondary,
                true,
            )
            .clicked()
            {
                self.font_popup = !self.font_popup;
            }

            if self.font_popup && font::library_ready() {
                ui.add_space(SPACE_XS);
                let lib = font::library();
                egui::Frame::NONE
                    .fill(if theme.reduce_transparency { p.bg_elevated } else { p.bg_glass_strong })
                    .corner_radius(CornerRadius::same(RADIUS_CARD as u8))
                    .stroke(Stroke::new(1.0, p.fresnel_rim.gamma_multiply(0.75)))
                    .inner_margin(Margin::same(SPACE_SM as i8))
                    .show(ui, |ui| {
                        glass_text_field(
                            ui,
                            theme,
                            &mut self.font_query,
                            tr(lang, "Search system or OFL font…"),
                            f32::INFINITY,
                            Some(Icon::Search),
                            false,
                            false,
                        );
                        ui.add_space(SPACE_XS);
                        let matches = lib.search(&self.font_query);
                        ui.label(
                            egui::RichText::new(fmt2(lang, "{0} fonts ({1} bundled OFL)", matches.len(), lib.bundled_families().len()))
                                .font(font_caption())
                                .color(p.text_tertiary),
                        );
                        egui::ScrollArea::vertical().max_height(180.0).show_rows(ui, 26.0, matches.len(), |ui, range| {
                            for f in &matches[range] {
                                let bundled = lib.bundled_families().contains(*f);
                                let label = if bundled { format!("{f}  · OFL") } else { (*f).clone() };
                                let active = **f == style.font_family;
                                let row_w = ui.available_width();
                                let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, 24.0), Sense::click());
                                if active || row_resp.hovered() {
                                    paint_surface(
                                        ui.painter(),
                                        row_rect,
                                        theme,
                                        GlassSpec {
                                            radius: RADIUS_CAPSULE,
                                            elevated: active,
                                            recessed: false,
                                            crystal_fill: if active { Some(p.accent) } else { None },
                                            accent_tint: None,
                                            hover_pos: row_resp.hover_pos(),
                                            hover_strength: if row_resp.hovered() { 0.85 } else { 0.0 },
                                            selected: false,
                                            focused: false,
                                            refraction: true,
                                        },
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(row_rect.min.x + 12.0, row_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    label,
                                    if active { font_body_bold() } else { font_caption() },
                                    if active { p.text_on_accent } else { p.text_primary },
                                );
                                if row_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if row_resp.clicked() {
                                    style.font_family = (*f).clone();
                                    self.font_popup = false;
                                }
                            }
                        });
                    });
            }

            ui.add_space(SPACE_XS);

            // Font weight selector (100..=900)
            let weight_opts: Vec<(u16, String)> = vec![
                (300, "300 · Light".into()),
                (400, "400 · Regular".into()),
                (500, "500 · Medium".into()),
                (600, "600 · SemiBold".into()),
                (700, "700 · Bold".into()),
                (800, "800 · ExtraBold".into()),
                (900, "900 · Black".into()),
            ];
            let weight_lbl = weight_opts
                .iter()
                .find(|(w, _)| *w == style.font_weight)
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| fmt1(lang, "Weight {0}", style.font_weight));
            ui.label(egui::RichText::new(tr(lang, "Font weight")).font(font_caption()).color(p.text_secondary));
            glass_dropdown(
                ui,
                theme,
                &mut self.motion,
                "font_weight_dd",
                &mut style.font_weight,
                &weight_lbl,
                &weight_opts,
                inner_w,
            );

            ui.add_space(SPACE_XS);

            // Font style chips: independent toggles (changing one never mutates another!)
            ui.label(egui::RichText::new(tr(lang, "Style & case")).font(font_caption()).color(p.text_secondary));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(SPACE_XS + 2.0, SPACE_XS + 2.0);
                let is_normal = !style.bold && !style.italic;
                if filter_chip(ui, theme, is_normal, tr(lang, "Normal")).clicked() {
                    style.bold = false;
                    style.italic = false;
                }
                if filter_chip(ui, theme, style.bold, tr(lang, "Bold")).clicked() {
                    style.bold = !style.bold;
                }
                if filter_chip(ui, theme, style.italic, tr(lang, "Italic")).clicked() {
                    style.italic = !style.italic;
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(SPACE_XS + 2.0, SPACE_XS + 2.0);
                for tc in [TextCase::Original, TextCase::Capitalize, TextCase::Uppercase, TextCase::Lowercase] {
                    let tc_lbl = tr_dyn(lang, tc.label());
                    if filter_chip(ui, theme, style.text_case == tc, &tc_lbl).clicked() {
                        style.text_case = tc;
                    }
                }
            });

            ui.add_space(SPACE_SM);
            egui::Grid::new("typo_grid").num_columns(2).spacing([SPACE_SM, SPACE_SM]).show(ui, |ui| {
                scrub_label_f32(ui, theme, tr(lang, "Size"), &mut style.size, 12.0..=400.0, 1.0, Some(96.0));
                ui.add(egui::Slider::new(&mut style.size, 12.0..=400.0).suffix(" pt"));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Letter spacing"), &mut style.letter_spacing, -10.0..=60.0, 0.25, Some(0.0));
                ui.add(egui::Slider::new(&mut style.letter_spacing, -10.0..=60.0));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Line height"), &mut style.line_height, 0.7..=2.0, 0.005, Some(1.2));
                ui.add(egui::Slider::new(&mut style.line_height, 0.7..=2.0));
                ui.end_row();
            });
        });

        ui.add_space(SPACE_SM);

        // Card 3: Appearance (Fill + Opacity, Stroke + Origin, Shadow + Blur + Opacity)
        glass_card(ui, theme, SPACE_MD, None, |ui| {
            ui.label(egui::RichText::new(tr(lang, "Appearance")).font(font_section()).color(p.text_primary));
            ui.add_space(SPACE_XS);

            let mut is_grad = matches!(style.fill, Fill::Gradient { .. });
            if segmented_control(
                ui,
                theme,
                &mut self.motion,
                "fill_mode_seg",
                &mut is_grad,
                &[(false, tr(lang, "Solid Color")), (true, tr(lang, "Gradient"))],
                true,
            ) {
                let c = style.fill.first_color();
                style.fill = if is_grad {
                    Fill::Gradient { stops: vec![c, [122, 92, 255, 255]], angle_deg: 0.0 }
                } else {
                    Fill::Solid(c)
                };
            }
            ui.add_space(SPACE_XS);
            ui.horizontal_wrapped(|ui| match &mut style.fill {
                Fill::Solid(c) => {
                    ui.label(egui::RichText::new(tr(lang, "Fill")).font(font_caption()).color(p.text_secondary));
                    color_edit(ui, c);
                }
                Fill::Gradient { stops, angle_deg } => {
                    ui.label(egui::RichText::new(tr(lang, "Colors")).font(font_caption()).color(p.text_secondary));
                    for s in stops.iter_mut() {
                        color_edit(ui, s);
                    }
                    scrub_label_f32(ui, theme, tr(lang, "Angle"), angle_deg, -360.0..=360.0, 1.0, Some(0.0));
                    ui.add(egui::DragValue::new(angle_deg).suffix("°"));
                }
            });

            ui.add_space(SPACE_XS);
            egui::Grid::new("opacity_grid").num_columns(2).spacing([SPACE_SM, SPACE_XS]).show(ui, |ui| {
                let mut op_pct = style.opacity * 100.0;
                let op_lbl = scrub_label_f32(ui, theme, tr(lang, "Opacity"), &mut op_pct, 0.0..=100.0, 0.5, Some(100.0));
                let op_sl = ui.add(egui::Slider::new(&mut op_pct, 0.0..=100.0).suffix("%").max_decimals(0)).changed();
                if op_lbl || op_sl {
                    style.opacity = (op_pct / 100.0).clamp(0.0, 1.0);
                }
                ui.end_row();
            });

            ui.add_space(SPACE_SM);
            ui.horizontal(|ui| {
                if let Some(s) = &mut style.stroke {
                    scrub_label_f32(ui, theme, tr(lang, "Stroke"), &mut s.width, 0.5..=30.0, 0.12, Some(4.0));
                } else {
                    ui.label(egui::RichText::new(tr(lang, "Stroke")).font(font_caption()).color(p.text_secondary));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut on = style.stroke.is_some();
                    if toggle_switch(ui, theme, &mut self.motion, "sw_stroke", &mut on) {
                        style.stroke = on.then_some(StrokeStyle {
                            color: [0, 0, 0, 255],
                            width: 4.0,
                            origin: StrokeOrigin::Outer,
                        });
                    }
                    if let Some(s) = &mut style.stroke {
                        color_edit(ui, &mut s.color);
                    }
                });
            });
            if let Some(s) = &mut style.stroke {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    scrub_label_f32(ui, theme, tr(lang, "Width"), &mut s.width, 0.5..=30.0, 0.12, Some(4.0));
                    ui.add(egui::Slider::new(&mut s.width, 0.5..=30.0).suffix(" px"));
                });
                ui.add_space(4.0);
                ui.label(egui::RichText::new(tr(lang, "Stroke origin")).font(font_caption()).color(p.text_tertiary));
                segmented_control(
                    ui,
                    theme,
                    &mut self.motion,
                    "stroke_origin_seg",
                    &mut s.origin,
                    &[
                        (StrokeOrigin::Inner, tr(lang, "Inner")),
                        (StrokeOrigin::Center, tr(lang, "Center")),
                        (StrokeOrigin::Outer, tr(lang, "Outer")),
                    ],
                    true,
                );
            }

            ui.add_space(SPACE_SM);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr(lang, "Shadow")).font(font_caption()).color(p.text_secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut on = style.shadow.is_some();
                    if toggle_switch(ui, theme, &mut self.motion, "sw_shadow", &mut on) {
                        style.shadow = on.then_some(ShadowStyle {
                            color: [0, 0, 0, 160],
                            dx: 0.0,
                            dy: 6.0,
                            blur: 8.0,
                            opacity: 1.0,
                        });
                    }
                    if let Some(s) = &mut style.shadow {
                        color_edit(ui, &mut s.color);
                    }
                });
            });
            if let Some(s) = &mut style.shadow {
                ui.add_space(4.0);
                egui::Grid::new("shadow_grid").num_columns(2).spacing([SPACE_SM, SPACE_XS]).show(ui, |ui| {
                    scrub_label_f32(ui, theme, tr(lang, "Blur"), &mut s.blur, 0.0..=60.0, 0.25, Some(8.0));
                    ui.add(egui::Slider::new(&mut s.blur, 0.0..=60.0).suffix(" px"));
                    ui.end_row();

                    let mut sop = s.opacity * 100.0;
                    let sl = scrub_label_f32(ui, theme, tr(lang, "Opacity"), &mut sop, 0.0..=100.0, 0.5, Some(100.0));
                    let ss = ui.add(egui::Slider::new(&mut sop, 0.0..=100.0).suffix("%").max_decimals(0)).changed();
                    if sl || ss {
                        s.opacity = (sop / 100.0).clamp(0.0, 1.0);
                    }
                    ui.end_row();
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    scrub_label_f32(ui, theme, "X", &mut s.dx, -200.0..=200.0, 0.5, Some(0.0));
                    ui.add(egui::DragValue::new(&mut s.dx).speed(0.5).suffix(" px"));
                    ui.add_space(SPACE_SM);
                    scrub_label_f32(ui, theme, "Y", &mut s.dy, -200.0..=200.0, 0.5, Some(6.0));
                    ui.add(egui::DragValue::new(&mut s.dy).speed(0.5).suffix(" px"));
                });
            }
        });

        ui.add_space(SPACE_SM);

        // Card 4: Layout & Position (including infinite manual X/Y positioning)
        glass_card(ui, theme, SPACE_MD, None, |ui| {
            ui.label(egui::RichText::new(tr(lang, "Layout & Position")).font(font_section()).color(p.text_primary));
            ui.add_space(SPACE_XS);
            ui.horizontal(|ui| {
                if filter_chip(ui, theme, (style.pos[1] - 0.16).abs() < 0.03, tr(lang, "Top")).clicked() {
                    style.pos[1] = 0.16;
                }
                if filter_chip(ui, theme, (style.pos[1] - 0.5).abs() < 0.03, tr(lang, "Center")).clicked() {
                    style.pos[1] = 0.5;
                }
                if filter_chip(ui, theme, (style.pos[1] - 0.84).abs() < 0.03, tr(lang, "Bottom")).clicked() {
                    style.pos[1] = 0.84;
                }
            });
            ui.add_space(SPACE_XS);

            segmented_control(
                ui,
                theme,
                &mut self.motion,
                "align_seg",
                &mut style.align,
                &[(Align::Left, tr(lang, "Left")), (Align::Center, tr(lang, "Center")), (Align::Right, tr(lang, "Right"))],
                true,
            );
            ui.add_space(SPACE_SM);

            egui::Grid::new("layout_grid").num_columns(2).spacing([SPACE_SM, SPACE_SM]).show(ui, |ui| {
                // Infinite / unbounded manual X & Y positioning (drag label or type any value!)
                scrub_label_f32(ui, theme, tr(lang, "Position X"), &mut style.pos[0], -100.0..=100.0, 0.002, Some(0.5));
                ui.add(
                    egui::Slider::new(&mut style.pos[0], 0.0..=1.0)
                        .clamping(egui::SliderClamping::Never)
                        .max_decimals(3),
                );
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Position Y"), &mut style.pos[1], -100.0..=100.0, 0.002, Some(0.5));
                ui.add(
                    egui::Slider::new(&mut style.pos[1], 0.0..=1.0)
                        .clamping(egui::SliderClamping::Never)
                        .max_decimals(3),
                );
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Max width"), &mut style.max_width_frac, 0.2..=1.0, 0.003, Some(0.86));
                ui.add(egui::Slider::new(&mut style.max_width_frac, 0.2..=1.0));
                ui.end_row();

                let mut ml = style.max_lines as i32;
                scrub_label_int(ui, theme, "max_lines", tr(lang, "Max lines"), &mut ml, 1..=3, 28.0, Some(2));
                style.max_lines = ml as u8;
                segmented_control(
                    ui,
                    theme,
                    &mut self.motion,
                    "lines_seg",
                    &mut style.max_lines,
                    &[(1, "1"), (2, "2"), (3, "3")],
                    false,
                );
                ui.end_row();

                let mut wpl = style.max_words_per_line as i32;
                scrub_label_int(ui, theme, "wpl", tr(lang, "Words/line"), &mut wpl, 0..=12, 16.0, Some(0));
                ui.add(egui::Slider::new(&mut wpl, 0..=12));
                style.max_words_per_line = wpl as u8;
                ui.end_row();
            });
        });

        ui.add_space(SPACE_SM);

        // Card 5: Motion, Timing & Visual Curve Presets + Custom Cubic-Bezier Editor
        glass_card(ui, theme, SPACE_MD, None, |ui| {
            ui.label(egui::RichText::new(tr(lang, "Timing & Animation")).font(font_section()).color(p.text_primary));
            ui.add_space(SPACE_XS);
            ui.label(egui::RichText::new(tr(lang, "Apply animation")).font(font_caption()).color(p.text_secondary));
            ui.add_space(4.0);
            segmented_control(
                ui,
                theme,
                &mut self.motion,
                "anim_granularity_seg",
                &mut style.anim_granularity,
                &[
                    (AnimGranularity::ByCue, tr(lang, "By cue")),
                    (AnimGranularity::ByWord, tr(lang, "By word")),
                ],
                true,
            );
            let gran_hint = match style.anim_granularity {
                AnimGranularity::ByCue => tr(lang, "The entire cue animates in at once with the effect."),
                AnimGranularity::ByWord => tr(lang, "Each word appears at its exact timestamp with the effect."),
            };
            ui.label(egui::RichText::new(gran_hint).font(font_caption()).color(p.text_tertiary));
            ui.add_space(SPACE_SM);
            egui::Grid::new("timing_grid").num_columns(2).spacing([SPACE_SM, SPACE_SM]).show(ui, |ui| {
                scrub_label_f32(ui, theme, tr(lang, "Speed"), &mut style.speed, 0.25..=3.0, 0.01, Some(1.0));
                ui.add(egui::Slider::new(&mut style.speed, 0.25..=3.0).suffix("×"));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "In"), &mut style.in_frac, 0.05..=1.0, 0.003, Some(0.30));
                ui.add(egui::Slider::new(&mut style.in_frac, 0.05..=1.0));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Hold (fixed)"), &mut style.hold_sec, 0.0..=10.0, 0.02, Some(captions_core::style::DEFAULT_HOLD_SEC));
                ui.add(egui::Slider::new(&mut style.hold_sec, 0.0..=6.0).suffix(" s"));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Out"), &mut style.out_frac, 0.0..=0.5, 0.003, Some(0.15));
                ui.add(egui::Slider::new(&mut style.out_frac, 0.0..=0.5));
                ui.end_row();

                scrub_label_f32(ui, theme, tr(lang, "Duration (0=auto)"), &mut style.duration_override, 0.0..=15.0, 0.02, Some(0.0));
                ui.add(egui::DragValue::new(&mut style.duration_override).range(0.0..=60.0).speed(0.05).suffix(" s").max_decimals(2));
                ui.end_row();
            });

            ui.add_space(SPACE_SM);
            ui.label(egui::RichText::new(tr(lang, "Animation curve (presets & custom)")).font(font_caption()).color(p.text_secondary));
            ui.add_space(4.0);
            curve_picker_widget(ui, theme, &mut style.curve);
        });

        if style.font_family != previous.font_family {
            self.cfg.last_font = Some(style.font_family.clone());
            self.save_cfg();
        }
        if style != previous {
            self.set_editing_style(def.id, style);
        }

        ui.add_space(SPACE_SM);

        // Card 6: Scope Apply Actions (All, Cue only, Word only, Reset)
        let dirty = srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project);
        glass_card(ui, theme, SPACE_MD, None, |ui| {
            ui.label(egui::RichText::new(tr(lang, "Apply Style")).font(font_section()).color(p.text_primary));
            ui.add_space(SPACE_XS);
            ui.horizontal_wrapped(|ui| {
                if tactile_button(ui, theme, &mut self.motion, "apply_all", tr(lang, "Apply to all"), None, ButtonTone::Secondary, !dirty).clicked() && !dirty {
                    let (def, st) = self.editing_style();
                    self.project.apply_to_all(def.id, &st);
                    self.notify(ToastKind::Success, tr(lang, "Style applied to all captions"));
                }
                if tactile_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "apply_sel",
                    tr(lang, "Cue only"),
                    None,
                    ButtonTone::Secondary,
                    !dirty && self.selected_cue.is_some(),
                )
                .clicked()
                    && !dirty
                {
                    if let Some(id) = self.selected_cue {
                        let (def, s) = self.editing_style();
                        if let Some(c) = self.project.cues.iter_mut().find(|c| c.id == id) {
                            c.template = Some(def.id.to_string());
                            c.style = Some(s);
                            self.notify(ToastKind::Success, fmt1(lang, "Style pinned to cue #{0}", id));
                        }
                    }
                }
                if tactile_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "apply_word",
                    tr(lang, "Word only"),
                    None,
                    ButtonTone::Secondary,
                    !dirty && self.selected_cue.is_some() && self.selected_word.is_some(),
                )
                .clicked()
                    && !dirty
                {
                    if let (Some(id), Some(wi)) = (self.selected_cue, self.selected_word) {
                        let (def, s) = self.editing_style();
                        if let Some(c) = self.project.cues.iter_mut().find(|c| c.id == id) {
                            if let Some(w) = c.words.get_mut(wi) {
                                w.style.template = Some(def.id.to_string());
                                w.full_style = Some(s);
                                let wn = w.word.clone();
                                self.notify(ToastKind::Success, fmt1(lang, "Style pinned to word \"{0}\" only", wn));
                            }
                        }
                    }
                }
                if tactile_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "reset_sel",
                    tr(lang, "Reset"),
                    None,
                    ButtonTone::Ghost,
                    !dirty && self.selected_cue.is_some(),
                )
                .clicked()
                    && !dirty
                {
                    if let (Some(id), Some(wi)) = (self.selected_cue, self.selected_word) {
                        if let Some(c) = self.project.cues.iter_mut().find(|c| c.id == id) {
                            if let Some(w) = c.words.get_mut(wi) {
                                w.emphasis = false;
                                w.style = WordStyleOverride::default();
                                w.full_style = None;
                                self.notify(ToastKind::Info, tr(lang, "Word reset to cue style"));
                            }
                        }
                    } else if let Some(c) = self.project.cues.iter_mut().find(|c| Some(c.id) == self.selected_cue) {
                        c.template = None;
                        c.style = None;
                        self.notify(ToastKind::Info, tr(lang, "Cue reset to project default"));
                    }
                }
            });
        });
    }

}
