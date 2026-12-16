use super::state::*;
use cadence::ai_director::{
    AiDirectorEvent,
    AiDownloadEvent,
};
use cadence::components::ToastKind;
use cadence::i18n::{fmt1, fmt2, fmt3, tr};
use cadence::transcribe::{
    list_history, run_timeline_track_transcription, run_transcription,
    save_history, timed_cues_from_transcript, TranscriptRecord,
};
use cadence::ui_state::{
    parse_port, srt_draft_dirty,
};
use cadence::{
    export_fcpxml_package, export_png_sequences, push, push_resolve, Placement,
    PushOptions, TrackChoice,
};
use captions_client::{
    ensure_resolve_bridge_installed, generate_token, launch_editor,
    port_open, ControlClient, Editor, EditorAdapter,
    ResolveStudioAdapter, SequenceInfo,
};
use captions_core::render::RenderSettings;
use std::time::Instant;

impl App {
    fn editor_port_token(&self) -> Result<(u16, Option<String>), &'static str> {
        let port = parse_port(&self.port_text)?;
        let t = self.token_text.trim();
        Ok((port, if t.is_empty() { None } else { Some(t.to_string()) }))
    }

    pub(super) fn switch_editor(&mut self, e: TargetEditor) {
        if self.editor == e {
            return;
        }
        self.editor = e;
        self.disconnect();
        match e {
            TargetEditor::FilmCraft => {
                self.port_text = self.cfg.filmcraft_port.unwrap_or(Editor::FilmCraft.default_port()).to_string();
                self.token_text = self.cfg.filmcraft_token.clone().unwrap_or_default();
            }
            TargetEditor::EffectCraft => {
                self.port_text = self.cfg.effectcraft_port.unwrap_or(Editor::EffectCraft.default_port()).to_string();
                self.token_text = self.cfg.effectcraft_token.clone().unwrap_or_default();
            }
            TargetEditor::DaVinciResolve => {
                self.port_text.clear();
                self.token_text.clear();
                let _ = ensure_resolve_bridge_installed();
            }
        }
    }

    pub(super) fn connect(&mut self) {
        let epoch = self.disconnect();
        if self.editor.is_resolve() {
            self.connecting = true;
            let (tx, editor) = (self.tx.clone(), self.editor);
            std::thread::spawn(move || {
                let r = ResolveStudioAdapter::connect()
                    .and_then(|mut c| c.inspect_sequence())
                    .map_err(|e| e.to_string());
                let _ = tx.send(Msg::Connected(editor, epoch, r));
            });
            return;
        }
        let ctrl_editor = self.editor.control_editor().unwrap();
        let (port, token) = match self.editor_port_token() {
            Ok(value) => value,
            Err(e) => {
                self.notify(ToastKind::Warning, e);
                return;
            }
        };
        match ctrl_editor {
            Editor::FilmCraft => {
                self.cfg.filmcraft_port = Some(port);
                self.cfg.filmcraft_token = token.clone();
            }
            Editor::EffectCraft => {
                self.cfg.effectcraft_port = Some(port);
                self.cfg.effectcraft_token = token.clone();
            }
        }
        self.save_cfg();
        self.connecting = true;
        let (tx, target_editor) = (self.tx.clone(), self.editor);
        std::thread::spawn(move || {
            let r = ControlClient::connect(ctrl_editor, port, token.as_deref())
                .and_then(|mut c| match c.sequence_info() {
                    Err(captions_client::ClientError::Remote(m))
                        if ctrl_editor == Editor::EffectCraft && m.to_lowercase().contains("no active comp") =>
                    {
                        Ok(SequenceInfo { width: 1920, height: 1080, fps: 30.0, playhead: 0.0, tracks: vec![], audio_tracks: vec![] })
                    }
                    other => other,
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Connected(target_editor, epoch, r));
        });
    }

    pub(super) fn refresh_sequence(&mut self, manual: bool) {
        if !self.connected || self.connecting || self.refreshing_sequence {
            return;
        }
        let epoch = self.connection_epoch.current();
        if self.editor.is_resolve() {
            self.refreshing_sequence = true;
            let (tx, editor) = (self.tx.clone(), self.editor);
            std::thread::spawn(move || {
                let r = ResolveStudioAdapter::connect()
                    .and_then(|mut c| c.inspect_sequence())
                    .map_err(|e| e.to_string());
                let _ = tx.send(Msg::SequenceRefreshed(editor, epoch, manual, r));
            });
            return;
        }
        let Some(ctrl_editor) = self.editor.control_editor() else {
            return;
        };
        let (port, token) = match self.editor_port_token() {
            Ok(value) => value,
            Err(e) => {
                if manual {
                    self.notify(ToastKind::Warning, e);
                }
                return;
            }
        };
        self.refreshing_sequence = true;
        let (tx, target_editor) = (self.tx.clone(), self.editor);
        std::thread::spawn(move || {
            let r = ControlClient::connect(ctrl_editor, port, token.as_deref())
                .and_then(|mut c| match c.sequence_info() {
                    Err(captions_client::ClientError::Remote(m))
                        if ctrl_editor == Editor::EffectCraft && m.to_lowercase().contains("no active comp") =>
                    {
                        Ok(SequenceInfo { width: 1920, height: 1080, fps: 30.0, playhead: 0.0, tracks: vec![], audio_tracks: vec![] })
                    }
                    other => other,
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::SequenceRefreshed(target_editor, epoch, manual, r));
        });
    }

    pub(super) fn disconnect(&mut self) -> u64 {
        self.connected = false;
        self.connecting = false;
        self.refreshing_sequence = false;
        self.info = None;
        self.track_idx = 0;
        self.connection_epoch.invalidate()
    }

    pub(super) fn launch(&mut self) {
        let lang = self.cfg.language;
        let Some(ctrl_editor) = self.editor.control_editor() else {
            self.notify(ToastKind::Info, tr(lang, "Open DaVinci Resolve Studio manually and click Connect."));
            return;
        };
        let (port, token) = match self.editor_port_token() {
            Ok(value) => value,
            Err(e) => {
                self.notify(ToastKind::Warning, tr(lang, e));
                return;
            }
        };
        let token = match token.map(Ok).unwrap_or_else(generate_token) {
            Ok(token) => token,
            Err(e) => {
                self.notify(ToastKind::Error, fmt1(lang, "Could not generate a secure token: {0}", e));
                return;
            }
        };
        if token.len() != 64 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
            self.notify(ToastKind::Warning, tr(lang, "Token must contain 64 hexadecimal characters."));
            return;
        }
        let epoch = self.disconnect();
        self.connecting = true;
        self.token_text = token.clone();
        self.notify(ToastKind::Info, fmt1(lang, "Launching {0}…", self.editor.name()));
        let (tx, target_editor) = (self.tx.clone(), self.editor);
        std::thread::spawn(move || {
            let r = launch_editor(ctrl_editor, port, &token).map_err(|e| e.to_string()).and_then(|mut child| {
                for _ in 0..80 {
                    if port_open(port) {
                        return Ok(());
                    }
                    match child.try_wait() {
                        Ok(Some(status)) if !status.success() => return Err(format!("process exited with {status}")),
                        Err(e) => return Err(e.to_string()),
                        _ => {}
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                Err(format!("control channel did not open on port {port} within 20 seconds"))
            });
            let _ = tx.send(Msg::Launched(target_editor, epoch, r));
        });
    }

    pub(super) fn start_push(&mut self, only: Option<Vec<u64>>) {
        let lang = self.cfg.language;
        if srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project) {
            self.notify(ToastKind::Warning, tr(lang, "Apply or discard SRT changes before pushing."));
            return;
        }
        if self.busy {
            return;
        }
        let mut project = self.project.clone();
        let track = match self.track_idx {
            0 => TrackChoice::Auto,
            1 => TrackChoice::New,
            n => self
                .info
                .as_ref()
                .and_then(|i| i.tracks.get(n - 2))
                .map(|t| TrackChoice::Existing(t.id.clone()))
                .unwrap_or(TrackChoice::Auto),
        };
        let opts = PushOptions {
            settings: self.settings(),
            placement: match self.place {
                PlaceMode::Srt => Placement::SrtTimes,
                PlaceMode::Playhead => Placement::Playhead,
                PlaceMode::Start => Placement::Start,
            },
            track,
            only,
            force: false,
        };
        if self.editor.is_resolve() {
            let tx = self.tx.clone();
            self.busy = true;
            self.notify(ToastKind::Info, tr(lang, "Rendering and pushing to DaVinci Resolve…"));
            std::thread::spawn(move || {
                let txl = tx.clone();
                let r = ResolveStudioAdapter::connect()
                    .map_err(|e| e.to_string())
                    .and_then(|mut c| {
                        push_resolve(&mut project, &mut c, &opts, &mut |m| {
                            let _ = txl.send(Msg::Log(m));
                        })
                    });
                let _ = tx.send(Msg::PushDone(r, project));
            });
            return;
        }
        let ctrl_editor = self.editor.control_editor().unwrap();
        let (port, token) = match self.editor_port_token() {
            Ok(value) => value,
            Err(e) => {
                self.notify(ToastKind::Warning, tr(lang, e));
                return;
            }
        };
        let tx = self.tx.clone();
        self.busy = true;
        self.notify(ToastKind::Info, tr(lang, "Rendering and pushing to editor…"));
        std::thread::spawn(move || {
            let txl = tx.clone();
            let r = ControlClient::connect(ctrl_editor, port, token.as_deref())
                .map_err(|e| e.to_string())
                .and_then(|mut c| {
                    push(&mut project, &mut c, &opts, &mut |m| {
                        let _ = txl.send(Msg::Log(m));
                    })
                });
            let _ = tx.send(Msg::PushDone(r, project));
        });
    }

    pub(super) fn start_fcpxml_export(&mut self) {
        let lang = self.cfg.language;
        if srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project) {
            self.notify(ToastKind::Warning, tr(lang, "Apply or discard SRT changes before exporting."));
            return;
        }
        let Some(dir) = rfd::FileDialog::new()
            .set_title(tr(lang, "Choose folder for the FCPXML package (DaVinci Resolve / FCP / Premiere)"))
            .pick_folder()
        else {
            return;
        };
        let project = self.project.clone();
        let settings = self.settings();
        let tx = self.tx.clone();
        self.busy = true;
        self.notify(ToastKind::Info, tr(lang, "Exporting FCPXML 1.10 package + alpha clips…"));
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let result = export_fcpxml_package(&project, settings, &dir, None, &mut |m| {
                let _ = tx_log.send(Msg::Log(m));
            });
            let _ = tx.send(Msg::FcpxmlDone(result));
        });
    }

    pub(super) fn start_png_export(&mut self) {
        let lang = self.cfg.language;
        if srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project) {
            self.notify(ToastKind::Warning, tr(lang, "Apply or discard SRT changes before exporting."));
            return;
        }
        let Some(dir) = rfd::FileDialog::new().set_title(tr(lang, "Choose folder for PNG sequences")).pick_folder() else {
            return;
        };
        let project = self.project.clone();
        let settings = self.settings();
        let tx = self.tx.clone();
        self.busy = true;
        self.notify(ToastKind::Info, tr(lang, "Exporting PNG sequences…"));
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let result = export_png_sequences(&project, settings, &dir, None, &mut |m| {
                let _ = tx_log.send(Msg::Log(m));
            });
            let _ = tx.send(Msg::PngDone(result));
        });
    }


    pub(super) fn start_transcription(&mut self) {
        if self.transcribing {
            return;
        }
        let ui_lang = self.cfg.language;
        let model = self.transcribe_model;
        let lang = self.transcribe_lang.clone();
        let tx = self.tx.clone();

        match self.transcribe_source {
            AudioSourceMode::LocalFile => {
                let Some(audio) = self.transcribe_audio.clone() else {
                    self.notify(ToastKind::Warning, tr(ui_lang, "Select an audio file from your computer first."));
                    return;
                };
                self.transcribing = true;
                self.transcribe_progress = 0.02;
                self.transcribe_status = fmt1(ui_lang, "Starting {0}…", tr(ui_lang, model.display_label()));
                self.notify(ToastKind::Info, fmt1(ui_lang, "Transcribing with {0}…", tr(ui_lang, model.display_label())));

                std::thread::spawn(move || {
                    let tx_prog = tx.clone();
                    let res = run_transcription(&audio, model, &lang, |pct, msg| {
                        let _ = tx_prog.send(Msg::TranscribeProgress(pct, msg));
                    });
                    let _ = tx.send(Msg::TranscribeDone(res));
                });
            }
            AudioSourceMode::TimelineTrack => {
                let Some(track) = self
                    .info
                    .as_ref()
                    .and_then(|i| i.audio_tracks.get(self.transcribe_audio_track_idx))
                    .cloned()
                else {
                    self.notify(ToastKind::Warning, tr(ui_lang, "Connect to an editor and choose a timeline audio track."));
                    return;
                };
                if track.clips.is_empty() {
                    self.notify(
                        ToastKind::Warning,
                        fmt1(ui_lang, "Track '{0}' has no audio clips with an accessible file.", track.name),
                    );
                    return;
                }
                self.transcribing = true;
                self.transcribe_progress = 0.02;
                self.transcribe_status = fmt1(ui_lang, "Extracting track '{0}'…", &track.name);
                self.notify(
                    ToastKind::Info,
                    fmt2(ui_lang, "Transcribing track '{0}' with {1}…", &track.name, tr(ui_lang, model.display_label())),
                );

                std::thread::spawn(move || {
                    let tx_prog = tx.clone();
                    let res = run_timeline_track_transcription(&track, model, &lang, |pct, msg| {
                        let _ = tx_prog.send(Msg::TranscribeProgress(pct, msg));
                    });
                    let _ = tx.send(Msg::TranscribeDone(res));
                });
            }
        }
    }

    pub(super) fn apply_transcript_to_cues(&mut self, record: &TranscriptRecord, replace: bool) {
        let lang = self.cfg.language;
        if srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project) {
            self.notify(ToastKind::Warning, tr(lang, "Apply or discard pending SRT before loading captions."));
            return;
        }
        let cues = timed_cues_from_transcript(record, self.transcribe_grouping);
        if cues.is_empty() {
            self.notify(ToastKind::Warning, tr(lang, "Transcript contains no words to apply."));
            return;
        }
        let offset = if replace {
            self.project.cues.clear();
            self.selected_cue = None;
            self.edit_selected = false;
            0.0
        } else {
            self.project.cues.iter().map(|c| c.end).fold(0.0, f64::max)
        };
        let count = cues.len();
        for c in cues {
            self.project.add_cue_with_words(c.start + offset, c.end + offset, &c.text, c.words);
        }
        self.selected_cue = self.project.cues.first().map(|c| c.id);
        self.srt_mode = false;
        self.t = 0.0;
        self.notify(
            ToastKind::Success,
            fmt3(lang, "{0} caption(s) generated ({1}) from {2}", count, tr(lang, self.transcribe_grouping.label()), &record.audio_name),
        );
    }

    pub(super) fn poll(&mut self) {
        let lang = self.cfg.language;
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(s) => self.say(s),
                Msg::Connected(e, epoch, r) if e == self.editor && self.connection_epoch.is_current(epoch) => {
                    self.connecting = false;
                    self.refreshing_sequence = false;
                    self.last_auto_sync = Instant::now();
                    match r {
                        Ok(info) => {
                            self.track_idx = match self.cfg.track.as_deref() {
                                Some("new") => 1,
                                Some(saved) => info
                                    .tracks
                                    .iter()
                                    .position(|t| serde_json::to_string(&t.id).ok().as_deref() == Some(saved))
                                    .map(|i| i + 2)
                                    .unwrap_or(0),
                                None => 0,
                            };
                            // Always apply the active timeline/sequence/comp resolution & orientation on connect.
                            self.res = RenderSettings {
                                width: info.width,
                                height: info.height,
                                fps: info.fps as f32,
                            };
                            self.override_res = false;
                            let spec = format!(
                                "{}×{} · {} @ {:.2} fps",
                                info.width,
                                info.height,
                                tr(lang, orientation_label(info.width, info.height)),
                                info.fps
                            );
                            self.notify(ToastKind::Success, fmt2(lang, "{0} connected ({1})", e.name(), spec));
                            self.connected = true;
                            self.info = Some(info);
                        }
                        Err(er) => {
                            self.connected = false;
                            self.notify(ToastKind::Error, fmt1(lang, "Failed to connect: {0}", er));
                        }
                    }
                }
                Msg::SequenceRefreshed(e, epoch, manual, r)
                    if e == self.editor && self.connection_epoch.is_current(epoch) =>
                {
                    self.refreshing_sequence = false;
                    self.last_auto_sync = Instant::now();
                    match r {
                        Ok(info) => {
                            let prev = self.info.as_ref().map(|i| (i.width, i.height, (i.fps * 100.0).round() as i64));
                            let next = (info.width, info.height, (info.fps * 100.0).round() as i64);
                            let changed = prev != Some(next);
                            self.track_idx = match self.cfg.track.as_deref() {
                                Some("new") => 1,
                                Some(saved) => info
                                    .tracks
                                    .iter()
                                    .position(|t| serde_json::to_string(&t.id).ok().as_deref() == Some(saved))
                                    .map(|i| i + 2)
                                    .unwrap_or(0),
                                None => 0,
                            };
                            let spec = format!(
                                "{}×{} · {} @ {:.2} fps",
                                info.width,
                                info.height,
                                tr(lang, orientation_label(info.width, info.height)),
                                info.fps
                            );
                            if manual {
                                self.res = RenderSettings {
                                    width: info.width,
                                    height: info.height,
                                    fps: info.fps as f32,
                                };
                                self.override_res = false;
                                self.notify(ToastKind::Success, fmt1(lang, "Timeline reloaded ({0})", spec));
                            } else if changed && !self.override_res {
                                self.res = RenderSettings {
                                    width: info.width,
                                    height: info.height,
                                    fps: info.fps as f32,
                                };
                                self.notify(ToastKind::Info, fmt1(lang, "Timeline updated ({0})", spec));
                            }
                            self.info = Some(info);
                        }
                        Err(er) => {
                            if manual {
                                self.notify(ToastKind::Error, fmt1(lang, "Failed to reload timeline: {0}", er));
                            }
                        }
                    }
                }
                Msg::Launched(e, epoch, r) if e == self.editor && self.connection_epoch.is_current(epoch) => match r {
                    Ok(()) => {
                        self.say(fmt1(lang, "{0} launched; connecting…", e.name()));
                        self.connect();
                    }
                    Err(er) => {
                        self.connecting = false;
                        self.notify(ToastKind::Error, fmt2(lang, "Could not launch {0}: {1}", e.name(), er));
                    }
                },
                Msg::Connected(_, _, _) | Msg::SequenceRefreshed(_, _, _, _) | Msg::Launched(_, _, _) => {}
                Msg::PushDone(r, p) => {
                    self.busy = false;
                    self.project.clips = p.clips;
                    self.project.editor_clips = p.editor_clips;
                    match r {
                        Ok(n) => self.notify(ToastKind::Success, fmt1(lang, "{0} clip(s) pushed/updated on timeline", n)),
                        Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Error pushing: {0}", e)),
                    }
                }
                Msg::PngDone(result) => {
                    self.busy = false;
                    match result {
                        Ok(n) => self.notify(ToastKind::Success, fmt1(lang, "{0} PNG sequence(s) exported", n)),
                        Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Error exporting PNG: {0}", e)),
                    }
                }
                Msg::FcpxmlDone(result) => {
                    self.busy = false;
                    match result {
                        Ok(res) => self.notify(
                            ToastKind::Success,
                            fmt2(lang, "FCPXML package exported ({0} clips): {1}", res.clip_count, res.fcpxml_path.display()),
                        ),
                        Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Error exporting FCPXML: {0}", e)),
                    }
                }
                Msg::TranscribeProgress(pct, status) => {
                    self.transcribe_progress = pct;
                    self.transcribe_status = status;
                }
                Msg::TranscribeDone(result) => {
                    self.transcribing = false;
                    match result {
                        Ok(record) => {
                            self.transcribe_progress = 1.0;
                            self.transcribe_status = fmt2(lang, "{0} words transcribed ({1})", record.total_words(), &record.language);
                            if let Err(e) = save_history(&self.transcript_dir, &record) {
                                self.say(fmt1(lang, "Could not save to history: {0}", e));
                            } else {
                                self.transcript_history = list_history(&self.transcript_dir);
                            }
                            self.apply_transcript_to_cues(&record, true);
                            self.active_transcript = Some(record);
                        }
                        Err(e) => {
                            self.transcribe_progress = 0.0;
                            self.transcribe_status.clear();
                            self.notify(ToastKind::Error, e);
                        }
                    }
                }
                Msg::AiDownload(ev) => match ev {
                    AiDownloadEvent::Progress { tier, stage, fraction } => {
                        self.ai_downloading = Some((tier, fraction, stage));
                    }
                    AiDownloadEvent::Done { tier } => {
                        self.ai_downloading = None;
                        self.ai_download_cancel = None;
                        self.cfg.ai_model_tier = tier;
                        self.cfg.ai_onboarding_dismissed = true;
                        self.save_cfg();
                        self.refresh_ai_cache();
                        self.notify(
                            ToastKind::Success,
                            fmt1(lang, "AI model {0} installed and ready to use!", tr(lang, tier.short_label())),
                        );
                    }
                    AiDownloadEvent::Cancelled => {
                        self.ai_downloading = None;
                        self.ai_download_cancel = None;
                        self.notify(ToastKind::Info, tr(lang, "AI model download cancelled."));
                    }
                    AiDownloadEvent::Error(e) => {
                        self.ai_downloading = None;
                        self.ai_download_cancel = None;
                        self.notify(ToastKind::Error, e);
                    }
                },
                Msg::AiDirector(ev) => match ev {
                    AiDirectorEvent::Progress(s) => {
                        self.ai_status = s;
                    }
                    AiDirectorEvent::Done { project, report } => {
                        self.ai_running = false;
                        self.ai_run_cancel = None;
                        self.ai_status.clear();
                        self.project = project;
                        self.selected_cue = self.project.cues.first().map(|c| c.id);
                        self.selected_word = None;
                        self.edit_selected = false;
                        self.srt_mode = false;
                        self.ai_last_summary = Some(report.summary.clone());
                        if let Some(note) = report.note {
                            self.say(note);
                        }
                        let mode_tag = if report.used_llm { tr(lang, "Local AI") } else { tr(lang, "Fast mode") };
                        self.notify(
                            ToastKind::Success,
                            fmt3(
                                lang,
                                "{0}: {1} highlighted cues, {2} emphasized words (Ctrl+Z to undo)",
                                mode_tag,
                                report.cues_styled,
                                report.words_styled,
                            ),
                        );
                    }
                    AiDirectorEvent::Cancelled => {
                        self.ai_running = false;
                        self.ai_run_cancel = None;
                        self.ai_status.clear();
                        self.notify(ToastKind::Info, tr(lang, "AI direction cancelled."));
                    }
                    AiDirectorEvent::Error(e) => {
                        self.ai_running = false;
                        self.ai_run_cancel = None;
                        self.ai_status.clear();
                        self.notify(ToastKind::Error, e);
                    }
                },
            }
        }
    }

}
