use super::state::*;
use cadence::components::{
    filter_chip,
    glass_text_field, icon_button, mono_badge, paint_icon, Icon,
};
use cadence::glass::{glass_card, paint_surface, GlassSpec};
use cadence::i18n::{fmt1, tr, tr_dyn, tr_template_desc};
use cadence::motion::SpringPreset;
use cadence::previews_gen::PREVIEWS;
use cadence::theme::{
    concentric_radius, font_body_bold, font_caption, font_title, Theme, CONTROL_HEIGHT, RADIUS_CARD, SPACE_LG, SPACE_SM, SPACE_XS,
};
use cadence::ui_state::{
    decode_gif, GifFrames,
};
use captions_core::templates::{self, TemplateDef};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

impl App {
    pub(super) fn template_gallery(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;

        // Header
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr(lang, "Templates")).font(font_title()).color(p.text_primary));
            mono_badge(ui, theme, &format!("{}", templates::all().len()), None);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let fav_active = self.category == TemplateCategory::Favorites;
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "toggle_fav_cat",
                    if fav_active { Icon::StarFilled } else { Icon::StarOutline },
                    tr(lang, "Show favorites only"),
                    fav_active,
                    28.0,
                )
                .clicked()
                {
                    self.category = if fav_active { TemplateCategory::All } else { TemplateCategory::Favorites };
                }
            });
        });

        ui.add_space(SPACE_XS);

        // Full-radius optical glass search input pill
        ui.horizontal(|ui| {
            let search_w = (ui.available_width() - if self.search.is_empty() { 0.0 } else { 36.0 }).max(80.0);
            glass_text_field(ui, theme, &mut self.search, tr(lang, "Search template…"), search_w, Some(Icon::Search), false, false);
            if !self.search.is_empty()
                && icon_button(ui, theme, &mut self.motion, "clear_search", Icon::Close, tr(lang, "Clear search"), false, CONTROL_HEIGHT).clicked()
            {
                self.search.clear();
            }
        });

        ui.add_space(SPACE_XS);

        // Category filter chips
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(SPACE_XS + 2.0, SPACE_XS + 2.0);
            for cat in [
                TemplateCategory::All,
                TemplateCategory::Viral,
                TemplateCategory::Kinetic,
                TemplateCategory::Typography,
                TemplateCategory::Effects,
                TemplateCategory::Highlight,
                TemplateCategory::Favorites,
            ] {
                let cat_lbl = tr_dyn(lang, cat.label());
                if filter_chip(ui, theme, self.category == cat, &cat_lbl).clicked() {
                    self.category = cat;
                }
            }
        });

        ui.add_space(SPACE_SM);

        // Clear target-scope banner showing whether clicking a template applies to a Word, a Cue, or the whole Project
        let word_target_info: Option<(String, Option<String>)> =
            self.selected_cue.zip(self.selected_word).and_then(|(cid, wi)| {
                self.project
                    .cues
                    .iter()
                    .find(|c| c.id == cid)
                    .and_then(|c| c.words.get(wi))
                    .map(|w| (w.word.clone(), w.style.template.clone()))
            });
        let mut clear_word_sel = false;
        if let Some((ref word_txt, ref word_tpl)) = word_target_info {
            glass_card(ui, theme, 8.0, Some(p.accent_rose), |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(fmt1(lang, "Target: Word \"{0}\"", word_txt))
                            .font(font_caption())
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, theme, &mut self.motion, "gal_clear_word", Icon::Close, tr(lang, "Back to cue"), false, 20.0).clicked() {
                            clear_word_sel = true;
                        }
                        if word_tpl.is_some() {
                            mono_badge(ui, theme, tr(lang, "custom"), Some(p.accent_rose));
                        }
                    });
                });
            });
            ui.add_space(SPACE_XS);
        } else if self.edit_selected {
            if let Some(cid) = self.selected_cue {
                glass_card(ui, theme, 8.0, Some(p.accent), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(fmt1(lang, "Target: Cue #{0}", cid))
                                .font(font_caption())
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            mono_badge(ui, theme, tr(lang, "individual"), Some(p.accent));
                        });
                    });
                });
                ui.add_space(SPACE_XS);
            }
        }
        if clear_word_sel {
            self.selected_word = None;
        }

        let q = self.search.trim().to_lowercase();
        let defs: Vec<&'static TemplateDef> = templates::all()
            .iter()
            .filter(|d| {
                let is_fav = self.cfg.favorites.contains(d.id);
                let match_q = q.is_empty()
                    || d.name.to_lowercase().contains(&q)
                    || d.id.contains(&q)
                    || d.description.to_lowercase().contains(&q)
                    || tr_template_desc(lang, d.id, d.description).to_lowercase().contains(&q);
                match_q && self.category.matches(d.id, is_fav)
            })
            .collect();

        if defs.is_empty() {
            ui.add_space(SPACE_LG);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(tr(lang, "No templates found")).font(font_body_bold()).color(p.text_secondary));
                ui.label(egui::RichText::new(tr(lang, "Try another search term or clear the filter.")).font(font_caption()).color(p.text_tertiary));
            });
            return;
        }

        let elapsed = self.started.elapsed().as_millis();
        let active_template: String = word_target_info
            .as_ref()
            .and_then(|(_, wt)| wt.clone())
            .unwrap_or_else(|| self.current_def().id.to_string());
        let mut chosen = None;
        let mut fav_toggle = None;
        let ctx = ui.ctx().clone();

        egui::ScrollArea::vertical().id_salt("template_cards_scroll").show(ui, |ui| {
            let avail = ui.available_width();
            let cols = if avail >= 280.0 { ((avail / 150.0).floor() as usize).clamp(2, 4) } else { 1 };
            let gap = SPACE_SM;
            let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(110.0);

            egui::Grid::new("template_cards_grid").spacing([gap, gap]).show(ui, |ui| {
                for (n, def) in defs.iter().enumerate() {
                    let card = self.cards.entry(def.id).or_insert_with(|| {
                        let bytes = PREVIEWS.iter().find(|(i, _)| *i == def.id).map(|(_, b)| *b).unwrap_or(&[]);
                        Card {
                            gif: decode_gif(bytes).unwrap_or(GifFrames {
                                size: [1, 1],
                                frames: vec![(vec![0; 4], 100)],
                                total_ms: 100,
                            }),
                            tex: None,
                            shown: usize::MAX,
                        }
                    });
                    // Respect reduce_motion: freeze cards at representative mid-animation frame.
                    let fi = if theme.reduce_motion {
                        card.gif.frames.len() / 2
                    } else {
                        card.gif.frame_at(elapsed)
                    };
                    if card.shown != fi || card.tex.is_none() {
                        let img = egui::ColorImage::from_rgba_unmultiplied(card.gif.size, &card.gif.frames[fi].0);
                        match &mut card.tex {
                            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                            None => card.tex = Some(ctx.load_texture(format!("card-{}", def.id), img, egui::TextureOptions::LINEAR)),
                        }
                        card.shown = fi;
                    }
                    let tex = card.tex.as_ref().unwrap();
                    let selected = active_template == def.id;
                    let is_fav = self.cfg.favorites.contains(def.id);

                    let pad = 5.0;
                    let thumb_w = (card_w - pad * 2.0).max(40.0);
                    let thumb_h = (thumb_w * 9.0 / 16.0).round();
                    let footer_h = 28.0;
                    let total_h = thumb_h + footer_h + pad * 2.0;

                    let (alloc_rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, total_h), Sense::click());
                    let cid = ui.make_persistent_id(("tpl_card", def.id));
                    let press = self.motion.animate(
                        cid.with("press"),
                        if resp.is_pointer_button_down_on() { 0.97 } else { 1.0 },
                        SpringPreset::Precise,
                    );
                    let hover = self.motion.animate(
                        cid.with("hover"),
                        if resp.hovered() { 1.0 } else { 0.0 },
                        SpringPreset::Responsive,
                    );
                    let rect = Rect::from_center_size(alloc_rect.center(), alloc_rect.size() * press);

                    paint_surface(
                        ui.painter(),
                        rect,
                        theme,
                        GlassSpec {
                            radius: RADIUS_CARD,
                            elevated: selected || hover > 0.25,
                            recessed: false,
                            crystal_fill: None,
                            accent_tint: if selected { Some(p.accent) } else { None },
                            hover_pos: resp.hover_pos(),
                            hover_strength: hover,
                            selected,
                            focused: resp.has_focus(),
                            refraction: true,
                        },
                    );

                    // Concentric rounded thumbnail rect
                    let thumb_rect = Rect::from_min_size(rect.min + Vec2::splat(pad), Vec2::new(thumb_w, thumb_h));
                    let thumb_r = CornerRadius::same(concentric_radius(RADIUS_CARD, pad) as u8);
                    ui.painter().rect_filled(thumb_rect, thumb_r, Color32::from_rgb(14, 15, 20));
                    ui.painter().add(
                        egui::epaint::RectShape::filled(thumb_rect, thumb_r, Color32::WHITE)
                            .with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))),
                    );
                    ui.painter().rect_stroke(thumb_rect, thumb_r, Stroke::new(1.0, p.hairline), StrokeKind::Inside);

                    // Active badge pill in top-left of selected thumbnail
                    if selected {
                        let b_rect = Rect::from_min_size(thumb_rect.min + Vec2::new(6.0, 6.0), Vec2::new(18.0, 18.0));
                        ui.painter().circle_filled(b_rect.center(), 9.0, p.accent);
                        paint_icon(ui.painter(), b_rect.center(), 10.0, Icon::Check, Color32::WHITE);
                    }

                    // Footer: Template name + Favorite star hit target
                    let footer_y = thumb_rect.max.y + footer_h * 0.5 + 1.0;
                    let star_rect = Rect::from_center_size(Pos2::new(rect.max.x - 16.0, footer_y), Vec2::splat(22.0));
                    let star_resp = ui.interact(star_rect, cid.with("fav"), Sense::click());
                    let star_scale = self.motion.animate(cid.with("fav_s"), 1.0, SpringPreset::Expressive);

                    let name_rect = Rect::from_min_max(
                        Pos2::new(rect.min.x + 8.0, thumb_rect.max.y + 2.0),
                        Pos2::new(star_rect.min.x - 4.0, rect.max.y - 2.0),
                    );
                    ui.painter().with_clip_rect(name_rect).text(
                        Pos2::new(name_rect.min.x, footer_y),
                        Align2::LEFT_CENTER,
                        def.name,
                        if selected { font_body_bold() } else { font_caption() },
                        if selected { p.text_primary } else { p.text_secondary.lerp_to_gamma(p.text_primary, hover) },
                    );

                    let star_col = if is_fav {
                        p.warning
                    } else if star_resp.hovered() {
                        p.text_primary
                    } else {
                        p.text_tertiary
                    };
                    paint_icon(
                        ui.painter(),
                        star_rect.center(),
                        12.0 * star_scale.clamp(0.75, 1.4),
                        if is_fav { Icon::StarFilled } else { Icon::StarOutline },
                        star_col,
                    );

                    if resp.hovered() || star_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if star_resp.clicked() {
                        fav_toggle = Some(def.id);
                        self.motion.impulse(cid.with("fav_s"), 1.0, 5.5, SpringPreset::Expressive);
                    } else if resp.clicked() {
                        chosen = Some(*def);
                    }

                    if (n + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        });

        if let Some(id) = fav_toggle {
            if !self.cfg.favorites.remove(id) {
                self.cfg.favorites.insert(id.to_string());
            }
            self.save_cfg();
        }
        if let Some(d) = chosen {
            self.select_template(d);
        }
        if !theme.reduce_motion {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }

    // ========================================================================
    // 3. Center Stage — Live Preview + Always-Accessible Cue Deck
    // ========================================================================

}
