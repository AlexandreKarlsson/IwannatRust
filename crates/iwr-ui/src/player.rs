//! Codecast player: plays a `Script` (parts → cues) on top of the visualizer.
//! Voice: browser TTS, a recorded audio file, or silent reading.

use crate::i18n::t;
use crate::icons::Icon;
use crate::md::Markdown;
use crate::State;
use dioxus::prelude::*;
use iwr_core::model::Span;
use iwr_core::script::{self, Cue, Question, Resolved, Script};
use iwr_core::views::Mode;
use std::rc::Rc;

/// A codecast diagram shown whole at this zoom or closer still reads; farther, the camera frames the cue's nodes.
const DIAGRAM_READABLE_K: f64 = 0.7;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Voice {
    Tts,
    Audio,
    Read,
}

/// Player state (all signals live in `State`; these helpers act on them).
impl State {
    pub fn load_script(&mut self, s: Script) {
        self.load_source(script::Source::Written(s));
    }

    /// Play a codecast from its source: told in English (generated tours need the project), and
    /// told again in the codecast language when it changes.
    pub fn load_source(&mut self, source: script::Source) {
        let project = self.project.read().clone();
        let s = match (&project, &source) {
            (Some(p), _) => source.tell(p, "en"),
            (None, script::Source::Written(s)) => s.clone(),
            (None, script::Source::Guide(_)) => return,
        };
        self.source.set(Some(Rc::new(source)));
        let mut pron = iwr_core::speech::builtin_pronounce();
        pron.extend(self.glossary_pronounce.read().iter().cloned());
        pron.extend(s.pronounce.iter().cloned());
        self.pronounce.set(Rc::new(pron));
        let s = Rc::new(s);
        self.script_src.set(Some(s.clone()));
        self.glossary_tr.set(None);
        self.script.set(Some(Rc::new(self.with_voice(&s, "en"))));
        self.part_idx.set(0);
        self.cue_idx.set(0);
        self.playing.set(false);
        self.answering.set(None);
        self.asked.set(vec![]);
        self.tts_gen += 1;
        // a recording plays unless the codecast's config asks for TTS or silent reading
        if self.has_recording() && !matches!(self.config.peek().voice.as_deref(), Some("tts" | "read")) {
            self.voice.set(Voice::Audio);
        }
        self.apply_cue();
        if self.lang.peek().as_str() != "en" {
            self.translate();
        }
        self.sub_script.set(None);
        self.check_subtitles();
    }

    /// The recorded voice that plays in `lang`: the listener's pick when it recorded this
    /// language, else the voice that recorded the most parts (`""`: none named).
    pub fn recording_voice(&self, s: &Script, lang: &str) -> String {
        let voices = iwr_core::i18n::recorded_voices(s, lang);
        let pick = self.rec_voice.peek().clone();
        if voices.iter().any(|(v, _)| *v == pick) {
            return pick;
        }
        voices.into_iter().map(|(v, _)| v).next().unwrap_or_default()
    }

    /// A script whose parts play the recordings of the chosen voice in `lang`.
    fn with_voice(&self, s: &Script, lang: &str) -> Script {
        let mut s = s.clone();
        let voice = self.recording_voice(&s, lang);
        iwr_core::i18n::use_voices(&mut s, lang, &voice);
        s
    }

    /// The browser voices to speak with, main and second: the viewer's picks, else the codecast's.
    pub fn tts_names(&self) -> (String, String) {
        let c = self.config.peek();
        let pick = |own: String, cfg: &Option<String>| if own.is_empty() { cfg.clone().unwrap_or_default() } else { own };
        (pick(self.tts_voice.peek().clone(), &c.tts_voice), pick(self.tts_voice2.peek().clone(), &c.tts_voice2))
    }

    /// Play the recordings of another voice (switches to recording mode), from the same cue.
    pub fn set_rec_voice(&mut self, voice: &str) {
        self.rec_voice.set(voice.to_string());
        self.save_settings();
        self.tts_gen += 1;
        self.playing.set(false);
        let lang = self.lang.peek().clone();
        // English starts again from the script as written; a translation keeps its text
        let base = if lang == "en" { self.script_src.peek().clone() } else { self.script.peek().clone() };
        if let Some(base) = base {
            self.script.set(Some(Rc::new(self.with_voice(&base, &lang))));
        }
        self.voice.set(Voice::Audio);
        self.apply_cue();
    }

    /// Play the codecast in another language (`en`: as written).
    pub fn set_lang(&mut self, code: &str) {
        if self.lang.peek().as_str() == code {
            return;
        }
        self.lang.set(code.to_string());
        self.tts_gen += 1;
        self.playing.set(false);
        document::eval("try { speechSynthesis.cancel(); } catch (e) {}");
        // recordings are in English: a translated codecast is spoken by TTS
        if code != "en" && *self.voice.peek() == Voice::Audio {
            self.voice.set(Voice::Tts);
        }
        if code == "en" {
            self.lang_info.set(String::new());
            self.glossary_tr.set(None);
            let src = self.script_src.peek().clone();
            if let Some(src) = src {
                self.script.set(Some(Rc::new(self.with_voice(&src, "en"))));
                if self.has_recording() {
                    self.voice.set(Voice::Audio);
                }
                self.apply_cue();
            }
        } else {
            // until the translation arrives: the English text, without its English recordings
            let src = self.script_src.peek().clone();
            if let Some(src) = src {
                let mut s = (*src).clone();
                iwr_core::i18n::use_voices(&mut s, "", "");
                self.script.set(Some(Rc::new(s)));
                self.translate();
            }
        }
    }

    /// Translate the English script and the glossary into `lang`: by the server's offline model
    /// (`/api/translate`), or from the map a static export ships (`translations/<lang>.json`).
    /// The script stays in English until the translation arrives; the position is kept.
    fn translate(&mut self) {
        let mut state = *self;
        let lang = self.lang.peek().clone();
        let Some(src) = self.script_src.peek().clone() else { return };
        let Some(p) = self.project.peek().clone() else { return };
        // tours and the built-in tour told in `lang` by iwr-core: only their author text is sent
        let Some(base) = self.told(&lang) else { return };
        let glossary = self.glossary.peek().clone();
        let name = iwr_core::i18n::lang(&lang).map(|l| l.name).unwrap_or(&lang).to_string();
        let live = *self.live.peek();
        spawn(async move {
            let names = iwr_core::i18n::names(&p);
            let texts = iwr_core::i18n::texts(&base, &glossary, &names);
            state.lang_info.set(t::player::translate_translating(texts.len(), &name));
            let map: Result<std::collections::HashMap<String, String>, String> = if live {
                fetch_translations(&lang, &texts).await.map(|done| texts.iter().cloned().zip(done).collect())
            } else {
                match fetch_text(&format!("{}translations/{lang}.json", crate::topics::static_base())).await {
                    Some(t) => serde_json::from_str(&t).map_err(|e| e.to_string()),
                    None => Err(t::player::translate_no_export(&name, &lang)),
                }
            };
            // the language or the script changed meanwhile: that one wins
            if *state.lang.peek() != lang || !state.script_src.peek().as_ref().is_some_and(|s| Rc::ptr_eq(s, &src)) {
                return;
            }
            match map {
                Ok(map) => {
                    let mut s = (*base).clone();
                    let mut g = (*glossary).clone();
                    iwr_core::i18n::apply(&mut s, &mut g, &names, &|t| map.get(t).cloned());
                    // parts recorded in this language (`codecast voice --lang`) play their recording
                    let voice = state.recording_voice(&s, &lang);
                    iwr_core::i18n::use_voices(&mut s, &lang, &voice);
                    state.glossary_tr.set(Some(Rc::new(g)));
                    state.script.set(Some(Rc::new(s)));
                    state.lang_info.set(String::new());
                    if state.has_recording() && *state.voice.peek() == Voice::Tts {
                        state.voice.set(Voice::Audio);
                    }
                    state.apply_cue();
                    // the translation is cached now: one more language for the subtitles
                    if live {
                        state.check_subtitles();
                    }
                }
                Err(e) => {
                    state.lang_info.set(t::player::translate_failed(&name, &e));
                    // what iwr-core told in this language still plays in it, author text as written
                    if !Rc::ptr_eq(&base, &src) {
                        let mut s = (*base).clone();
                        iwr_core::i18n::unmark(&mut s);
                        iwr_core::i18n::use_voices(&mut s, "", "");
                        state.script.set(Some(Rc::new(s)));
                        state.apply_cue();
                    }
                }
            }
        });
    }

    /// The loaded codecast as told in `lang` before machine translation: told again by iwr-core
    /// when it speaks `lang` itself (generated text in `lang`, author text marked), else the
    /// English source.
    pub fn told(&self, lang: &str) -> Option<Rc<Script>> {
        let src = self.script_src.peek().clone()?;
        if !script::Source::told_in(lang) {
            return Some(src);
        }
        match (self.source.peek().clone(), self.project.peek().clone()) {
            (Some(source), Some(p)) => Some(Rc::new(source.tell(&p, lang))),
            _ => Some(src),
        }
    }

    /// Questions to offer for the current cue: the script's own, then glossary terms the cue
    /// mentions that were not answered yet.
    pub fn questions(&self) -> Vec<Question> {
        let Some(cue) = self.current_cue() else { return vec![] };
        let use_glossary = *self.glossary_on.read() && self.script.read().as_ref().map(|s| s.glossary).unwrap_or(true);
        let g = self.glossary_tr.read().clone().unwrap_or_else(|| self.glossary.read().clone());
        let asked = self.asked.read().clone();
        let empty: Vec<iwr_core::glossary::Entry> = vec![];
        let own: Vec<Question> = cue.questions.iter().filter(|q| !asked.iter().any(|a| a == &q.ask)).cloned().collect();
        // glossary terms are found in the English text, whatever the language played
        let say = self.script_src.read().as_ref().and_then(|s| s.parts.get(*self.part_idx.read())?.cues.get(*self.cue_idx.read()).map(|c| c.say.clone())).unwrap_or(cue.say);
        let cue = Cue { questions: own, say, ..Default::default() };
        iwr_core::glossary::questions_for(&cue, if use_glossary { &g } else { &empty }, &asked, 4)
    }

    /// Answer a question: pause the codecast, show what the answer points at, speak it.
    pub fn ask(&mut self, q: Question) {
        let was_playing = *self.playing.read();
        self.resume_after_answer.set(was_playing);
        self.tts_gen += 1;
        if *self.voice.read() == Voice::Audio {
            document::eval("try { const a = document.getElementById('iwr-audio'); if (a) a.pause(); } catch (e) {}");
        }
        self.playing.set(false);
        document::eval("try { speechSynthesis.cancel(); } catch (e) {}");
        let project = self.project.read().clone();
        if let Some(p) = project {
            if let Some(sd) = &q.side {
                let side = self.script.read().as_ref().and_then(|s| s.parts.get(*self.part_idx.read())).and_then(|part| script::find_side(part, sd).ok().flatten());
                self.set_side(side);
            }
            self.apply_directives(&p, q.show.as_deref(), q.hl.as_ref(), q.code.as_deref());
        }
        self.answering.set(Some(q));
    }

    /// Done with the answer: remember it, restore the cue, resume if the codecast was playing.
    pub fn finish_answer(&mut self) {
        let Some(q) = self.answering.read().clone() else { return };
        let key = q.term.clone().unwrap_or_else(|| q.ask.clone());
        if !self.asked.read().contains(&key) {
            self.asked.write().push(key);
        }
        self.answering.set(None);
        document::eval("try { speechSynthesis.cancel(); } catch (e) {}");
        self.tts_gen += 1;
        self.apply_cue();
        if *self.resume_after_answer.read() {
            self.resume_after_answer.set(false);
            if *self.voice.read() == Voice::Audio && !self.uses_tts() {
                document::eval("try { const a = document.getElementById('iwr-audio'); if (a) a.play().catch(() => {}); } catch (e) {}");
            } else {
                self.playing.set(true);
            }
        }
    }

    /// A relative `audio:` name resolved against the codecast directory URL.
    fn audio_src(&self, name: &str) -> String {
        self.cast_src(name)
    }

    /// A file of the codecast (a recording, a picture of a note or a scene) by its relative
    /// name: the codecast directory URL in front; web and absolute addresses stay as they are.
    pub fn cast_src(&self, name: &str) -> String {
        if name.contains("://") || name.starts_with("data:") || name.starts_with('/') {
            name.to_string()
        } else {
            format!("{}{}", self.audio_base.read(), name)
        }
    }

    /// Does the current part have a recording of its own (`[t]` times relative to it)?
    pub fn part_has_audio(&self) -> bool {
        self.script.read().as_ref().and_then(|s| s.parts.get(*self.part_idx.read())).map(|p| p.audio.is_some()).unwrap_or(false)
    }

    /// The recording to play now: the part's own, else the script's, else the one given from outside
    /// (English only). A translated script carries the recordings of its language (`audio.ja:`).
    pub fn effective_audio(&self) -> Option<String> {
        let s = self.script.read().clone();
        if let Some(s) = &s {
            if let Some(a) = s.parts.get(*self.part_idx.read()).and_then(|p| p.audio.as_deref()) {
                return Some(self.audio_src(a));
            }
            if let Some(a) = &s.audio {
                return Some(self.audio_src(a));
            }
        }
        self.audio_url.read().clone().filter(|_| self.lang.read().as_str() == "en")
    }

    /// Is there any recording: the script's, a part's, or one given from outside?
    pub fn has_recording(&self) -> bool {
        self.lang.read().as_str() == "en" && self.audio_url.read().is_some() || self.script.read().as_ref().is_some_and(|s| s.audio.is_some() || s.parts.iter().any(|p| p.audio.is_some()))
    }

    /// Is the current cue spoken by browser TTS: TTS mode, or recording mode on a part without a
    /// recording (none made, or dropped by the loader because the text changed since).
    pub fn uses_tts(&self) -> bool {
        match *self.voice.read() {
            Voice::Tts => true,
            Voice::Audio => self.effective_audio().is_none(),
            Voice::Read => false,
        }
    }

    /// How fast the voice goes compared with its recording: the playback speed while a recording
    /// plays, 1 otherwise (TTS has its own rate, a video is rendered as recorded).
    pub fn pace(&self) -> f64 {
        if *self.voice.read() == Voice::Audio && !*self.render.read() { *self.speed.read() } else { 1.0 }
    }

    /// A length as shown: a recording played faster lasts less.
    pub fn paced(&self, (secs, measured): (f64, bool)) -> (f64, bool) {
        (if measured { secs / self.pace() } else { secs }, measured)
    }

    /// In recording mode, move the player head to the current cue's `[t]`.
    pub fn seek_audio(&self) {
        if *self.voice.read() != Voice::Audio {
            return;
        }
        let Some(t) = self.current_cue().and_then(|c| c.t) else { return };
        document::eval(&format!("try {{ const a = document.getElementById('iwr-audio'); if (a) a.currentTime = {:.3}; }} catch (e) {{}}", t));
    }

    /// Video render mode (`?render=N&voice=V&lang=L&sub=S`, driven by `codecast video`): part
    /// `part` with the recordings of `voice` (`""`: the default one), subtitles in `sub` (`""`:
    /// none), nothing played. `?lang=` was already applied by the settings loader, and the
    /// translation, if any, may still be on its way. The renderer moves the time through
    /// `window.__codecastTime(t)` (set up by the audio effect) once `window.__codecastReady`.
    pub fn start_render(&mut self, part: usize, voice: &str, sub: &str) {
        self.render.set(true);
        self.welcome_open.set(false);
        self.rec_voice.set(voice.to_string());
        let lang = self.lang.peek().clone();
        if lang == "en" {
            if let Some(src) = self.script_src.peek().clone() {
                self.script.set(Some(Rc::new(self.with_voice(&src, "en"))));
            }
            self.voice.set(Voice::Audio);
        } else if self.glossary_tr.peek().is_some() {
            // translated already: take the recordings of the voice asked for
            let cur = self.script.peek().clone();
            if let Some(cur) = cur {
                self.script.set(Some(Rc::new(self.with_voice(&cur, &lang))));
            }
            self.voice.set(Voice::Audio);
        }
        self.tour.set(false);
        self.goto_part(part);
        self.sub_lang.set(sub.to_string());
        self.build_subtitles();
    }

    /// The codecast button: the project's own codecast again, else the built-in tour.
    pub fn start_codecast(&mut self) {
        let own = self.own_script.peek().clone();
        match own {
            Some((s, audio, base)) => {
                self.audio_url.set(audio);
                self.audio_base.set(base);
                self.load_script((*s).clone());
            }
            // topics and no general codecast: the plan page offers the topics
            None if self.has_topics() => {
                self.close_pages();
                self.set_mode(Mode::Plan);
            }
            None => self.start_builtin_guide(None),
        }
    }

    pub fn start_builtin_guide(&mut self, root: Option<usize>) {
        if self.project.read().is_none() {
            return;
        }
        self.audio_url.set(None);
        self.voice.set(Voice::Tts);
        self.load_source(script::Source::Guide(root));
    }

    pub fn stop_script(&mut self) {
        self.script.set(None);
        self.ended.set(false);
        self.playing.set(false);
        self.tts_gen += 1;
        self.hl.set(vec![]);
        self.hl_ids.set(vec![]);
        self.hl_dirs.set(vec![]);
        self.focus.set(None);
        self.spot.set(None);
        self.zoom.set(None);
        if matches!(*self.mode.read(), Mode::Diagram | Mode::Chart | Mode::Scene | Mode::Plan) {
            self.set_mode(Mode::Code);
        }
        self.diagram.set(None);
        self.chart.set(None);
        self.scene.set(None);
        self.diagram_ops.set(vec![]);
        self.side.set(None);
        self.code_mark.set(None);
        document::eval("try { speechSynthesis.cancel(); } catch (e) {}");
    }

    /// The diagram `@ diagram[:ref]` names in the current part.
    /// Show `side` in the side panel. The same content keeps its `Rc`, so the panel flashes only
    /// when what it shows really changes.
    fn set_side(&mut self, side: Option<script::Side>) {
        if self.side.peek().as_deref() == side.as_ref() {
            return;
        }
        self.side.set(side.map(Rc::new));
    }

    pub fn find_diagram(&self, r: Option<&str>) -> Option<iwr_core::diagram::Diagram> {
        let s = self.script.read().clone()?;
        let part = s.parts.get(*self.part_idx.read())?;
        script::find_diagram(part, r).cloned()
    }

    pub fn current_cue(&self) -> Option<Cue> {
        let s = self.script.read().clone()?;
        s.parts.get(*self.part_idx.read())?.cues.get(*self.cue_idx.read()).cloned()
    }

    /// Move by `delta` cues inside the current part. Returns false at the part boundary.
    pub fn step(&mut self, delta: i64) -> bool {
        let Some(s) = self.script.read().clone() else { return false };
        let part = *self.part_idx.read();
        let n = s.parts.get(part).map(|p| p.cues.len()).unwrap_or(0) as i64;
        let cur = *self.cue_idx.read() as i64;
        let next = cur + delta;
        if next < 0 || next >= n {
            return false;
        }
        self.cue_idx.set(next as usize);
        self.apply_cue();
        self.seek_audio();
        true
    }

    /// Next cue; at the end of a part, the next part when the full tour is on.
    /// Returns false when there is nothing more to play.
    pub fn advance(&mut self) -> bool {
        if self.step(1) {
            return true;
        }
        let n = self.script.read().as_ref().map(|s| s.parts.len()).unwrap_or(0);
        let part = *self.part_idx.read();
        if *self.tour.read() && part + 1 < n {
            self.goto_part(part + 1);
            return true;
        }
        // the last cue of the last part was played: the topics are proposed
        if part + 1 >= n {
            self.ended.set(true);
        }
        false
    }

    /// Play the whole codecast from its first cue, part after part.
    pub fn start_tour(&mut self) {
        if self.script.read().is_none() {
            self.start_codecast();
        }
        self.tour.set(true);
        self.part_idx.set(0);
        self.cue_idx.set(0);
        self.tts_gen += 1;
        self.apply_cue();
        self.seek_audio();
        self.playing.set(true);
    }

    pub fn goto_part(&mut self, part: usize) {
        self.part_idx.set(part);
        self.cue_idx.set(0);
        self.tts_gen += 1;
        self.apply_cue();
        self.seek_audio();
    }

    /// Play pressed: the current cue takes the stage again, whatever the viewer opened while it
    /// was paused (the plan page, the cast map, another view): its part's last `@` line comes back.
    pub fn take_stage(&mut self) {
        if self.script.peek().is_none() {
            return;
        }
        self.close_pages();
        self.apply_cue_staged(true);
    }

    /// Apply the current cue: view, root/scope, highlights, code mark, camera.
    pub fn apply_cue(&mut self) {
        let plan = *self.mode.peek() == Mode::Plan;
        self.apply_cue_staged(plan);
    }

    /// `apply_cue`; `restage`: a cue without its own `@` line brings back the view its part's last
    /// `@` line set (the viewer is not on that stage: the plan page, a view opened while paused).
    fn apply_cue_staged(&mut self, restage: bool) {
        if *self.ended.peek() {
            self.ended.set(false);
        }
        let Some(p) = self.project.read().clone() else { return };
        let Some(cue) = self.current_cue() else { return };
        // `>` lines are sticky inside a part: replay them from its first cue
        let (part, cue_idx) = (*self.part_idx.read(), *self.cue_idx.read());
        let ops: Vec<iwr_core::diagram::Op> = self
            .script
            .read()
            .as_ref()
            .and_then(|s| s.parts.get(part))
            .map(|part| part.cues.iter().take(cue_idx + 1).flat_map(|c| c.ops.iter().cloned()).collect())
            .unwrap_or_default();
        self.diagram_ops.set(ops);
        // chart markers of this cue fire as the voice reaches them; stepping by hand shows them all
        let frac = if *self.playing.peek() && *self.voice.peek() != Voice::Read { 0.0 } else { 1.0 };
        if *self.cue_frac.peek() != frac {
            self.cue_frac.set(frac);
        }
        // `|` lines are sticky inside a part too
        let side = self.script.read().as_ref().and_then(|s| s.parts.get(part)).and_then(|part| script::side_at(part, cue_idx));
        self.set_side(side);
        // and `+` lines: the enlarged panel, or the part of the app in the light
        let focus = self.script.read().as_ref().and_then(|s| s.parts.get(part)).and_then(|part| script::focus_at(part, cue_idx));
        let (panel, spot, zoom) = match focus {
            Some(script::Focus::Panel(p)) => (Some(p), None, None),
            Some(script::Focus::Spot(s)) => (None, Some(s), None),
            Some(script::Focus::Zoom(on)) => (None, None, Some(on.unwrap_or(""))),
            None => (None, None, None),
        };
        if *self.zoom.peek() != zoom {
            self.zoom.set(zoom);
        }
        match panel {
            Some(script::Panel::Files) => self.files_tab.set(true),
            Some(script::Panel::Items) => self.files_tab.set(false),
            _ => {}
        }
        if *self.focus.peek() != panel {
            self.focus.set(panel);
        }
        if *self.spot.peek() != spot {
            self.spot.set(spot);
        }
        // the plan page is a menu, not a stage: a cue played over it (`?page=plan`, the plan
        // button, a jump from the cast map) brings back the view its part's last `@` line set
        let show = cue.show.clone().or_else(|| {
            if !restage {
                return None;
            }
            let s = self.script.read();
            s.as_ref()?.parts.get(part)?.cues.iter().take(cue_idx + 1).rev().find_map(|c| c.show.clone())
        });
        self.apply_directives(&p, show.as_deref(), cue.hl.as_ref(), cue.code.as_deref());
    }

    /// Apply `@` / `!` / `=` directives (of a cue or of an answer), then move the camera.
    pub fn apply_directives(&mut self, p: &Rc<iwr_core::model::Project>, show: Option<&str>, hl: Option<&Vec<String>>, code: Option<&str>) {
        self.hovered.set(None);
        self.hover_span.set(None);
        self.animate.set(true);
        if let Some(show) = show {
            let (mode, r) = script::parse_show(show);
            if let Some(m) = mode {
                if m != *self.mode.read() {
                    self.mode.set(m);
                    if !matches!(m, Mode::Code | Mode::Chart | Mode::Scene | Mode::Plan) {
                        self.views_open.set(true);
                    }
                }
                if m == Mode::Diagram {
                    let d = self.find_diagram(r);
                    self.diagram.set(d.map(Rc::new));
                } else if m == Mode::Chart {
                    let c = self.script.read().as_ref().and_then(|s| s.parts.get(*self.part_idx.read())).and_then(|part| script::find_chart(part, r)).cloned();
                    self.chart.set(c.map(Rc::new));
                } else if m == Mode::Scene {
                    let s = self.script.read().as_ref().and_then(|s| s.parts.get(*self.part_idx.read())).and_then(|part| script::find_scene(part, r)).cloned();
                    self.scene.set(s.map(Rc::new));
                } else if let Some(r) = r {
                    if let Some(res) = script::resolve(p, r) {
                        if let Some(mid) = res.module {
                            self.set_scope(Some(mid));
                        } else if res.item.is_none() {
                            // a file: open it in the Code view
                            self.code_file.set(Some(res.span.file));
                            self.selected.set(None);
                        } else if let Some(item) = res.item {
                            match m {
                                Mode::Code => self.open_in_code(item),
                                Mode::CallTree | Mode::Sequence | Mode::ControlFlow | Mode::BranchTree => {
                                    self.set_root(Some(item));
                                    self.selected.set(Some(item));
                                }
                                _ => {
                                    self.set_scope(Some(p.item(item).module));
                                    self.selected.set(Some(item));
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(refs) = hl {
            self.hl_ids.set(refs.clone());
            // in a diagram the refs are node ids, and the side panel's fields or nodes are its
            // own: don't select project items that share a name
            let in_diagram = matches!(*self.mode.read(), Mode::Diagram | Mode::Chart | Mode::Scene);
            let side_ids = self.side.read().as_ref().map(|s| s.ids()).unwrap_or_default();
            let resolved: Vec<Resolved> = if in_diagram { vec![] } else { refs.iter().filter(|r| !side_ids.contains(r)).filter_map(|r| script::resolve(p, r)).collect() };
            // folders: refs that are not a file, an item or a module
            let dirs: Vec<String> = if in_diagram { vec![] } else { refs.iter().filter(|r| !side_ids.contains(r) && script::resolve(p, r).is_none()).filter_map(|r| script::resolve_dir(p, r)).collect() };
            let files: Vec<usize> = resolved.iter().filter(|r| r.item.is_none() && r.module.is_none() && !r.inner).map(|r| r.span.file).collect();
            if !files.is_empty() || !dirs.is_empty() {
                self.show_in_tree(p, &files, &dirs);
            }
            self.hl_dirs.set(dirs);
            // in the Code view open the blocks that contain the highlight
            if *self.mode.read() == Mode::Code {
                for r in &resolved {
                    if r.item.is_none() && r.module.is_none() {
                        self.code_file.set(Some(r.span.file));
                    }
                    if let Some(item) = r.item {
                        self.code_file.set(Some(r.span.file));
                        let mut ob = self.open_blocks.write();
                        ob.insert(format!("i{}", item));
                        if let Some(f) = p.item(item).fn_info() {
                            if let Some(impl_id) = f.impl_id {
                                ob.insert(format!("i{}", impl_id));
                            }
                            if let Some(root) = &f.blocks {
                                open_path(root, &r.span, item, &mut ob);
                            }
                        }
                    }
                }
            }
            if let Some(first) = resolved.first() {
                self.selected_span.set(Some(first.span));
                if let Some(item) = first.item {
                    self.selected.set(Some(item));
                }
            }
            self.hl.set(resolved);
        }
        // a ref by text underlines the quoted text, not the block it glows
        self.code_mark.set(code.and_then(|c| script::resolve(p, c)).map(|r| r.mark.unwrap_or(r.span)));
        if let Some(m) = *self.code_mark.read() {
            self.selected_span.set(Some(m));
        }
        self.camera();
    }

    /// Close every folder of the file tree but the highlighted ones and those on the way to a
    /// highlighted file or folder, then scroll the tree to the first of them.
    fn show_in_tree(&mut self, p: &iwr_core::model::Project, files: &[usize], dirs: &[String]) {
        let mut closed: std::collections::HashSet<String> = p.files.iter().flat_map(|f| f.path.match_indices('/').map(|(i, _)| f.path[..i].to_string()).collect::<Vec<_>>()).collect();
        let paths = files.iter().map(|f| p.file(*f).path.clone()).chain(dirs.iter().map(|d| format!("{}/", d)));
        let mut first = None;
        for path in paths {
            for (i, _) in path.match_indices('/') {
                closed.remove(&path[..i]);
            }
            first.get_or_insert(path.trim_end_matches('/').to_string());
        }
        self.closed_dirs.set(closed);
        self.files_tab.set(true);
        if let Some(f) = first {
            self.scroll_to(&format!("ft-{}", f));
        }
    }

    /// Place the camera on the highlight (the Code view scrolls instead; the plan page is a
    /// list). It replaces the fit that a scope / root / mode change asked for. Under `+ zoom`
    /// it frames every highlighted node instead of centring the first.
    pub fn camera(&mut self) {
        let req = *self.fit_request.peek();
        self.fit_done.set(req);
        if !matches!(*self.mode.read(), Mode::Code | Mode::Chart | Mode::Scene | Mode::Plan) {
            let graph = self.build_graph();
            let hl = self.hl.read().clone();
            let ids = self.hl_ids.read().clone();
            let in_diagram = *self.mode.read() == Mode::Diagram;
            let lit: Vec<&iwr_core::views::VNode> = graph.nodes.iter().filter(|n| if in_diagram { ids.contains(&n.id) } else { crate::canvas::hl_hit(n, &hl) }).collect();
            let zoom = *self.zoom.peek() == Some("");
            if let Some(n) = lit.first() {
                let (x, y, w, h) = (n.x, n.y, n.w, n.h);
                self.fit(&graph);
                if zoom {
                    self.frame(&lit);
                } else if in_diagram {
                    // a codecast's diagram is a picture: keep it whole while its text stays
                    // readable, else bring every lit node in and keep the picture against the edges
                    if self.view.read().k < DIAGRAM_READABLE_K {
                        let k = self.view.read().k.clamp(0.8, 1.2);
                        self.view.write().k = k;
                        let (x1, y1) = lit.iter().fold((f64::MAX, f64::MAX), |(x, y), n| (x.min(n.x), y.min(n.y)));
                        let (x2, y2) = lit.iter().fold((f64::MIN, f64::MIN), |(x, y), n| (x.max(n.x + n.w), y.max(n.y + n.h)));
                        self.center_on(x1, y1, x2 - x1, y2 - y1);
                        self.clamp_to(&graph);
                    }
                } else {
                    let k = self.view.read().k.clamp(0.8, 1.2);
                    self.view.write().k = k;
                    self.center_on(x, y, w, h);
                }
            } else {
                self.fit(&graph);
            }
        }
    }

    /// Pan so the graph covers the canvas where it is bigger than it (no empty band beside it),
    /// and stays centred along an axis where it is smaller.
    fn clamp_to(&mut self, g: &iwr_core::views::Graph) {
        let (_, _, cw, ch) = *self.canvas_rect.read();
        let cw = if cw > 0.0 { cw } else { 800.0 };
        let ch = if ch > 0.0 { ch } else { 600.0 };
        let mut v = *self.view.read();
        let clamp = |t: f64, size: f64, view: f64| {
            const M: f64 = 20.0;
            if size + 2.0 * M <= view { (view - size) / 2.0 } else { t.clamp(view - size - M, M) }
        };
        v.tx = clamp(v.tx, g.width * v.k, cw);
        v.ty = clamp(v.ty, g.height * v.k, ch);
        self.view.set(v);
    }

    /// `+ zoom` on a graph: the camera as close as `nodes` all fit in the canvas, but no closer
    /// than the box text (13 px) reaching ~17 px on a 1080p screen (15 to 22 px with the
    /// canvas height, as `tutorial::Zoom`), and never farther than the whole graph's fit.
    fn frame(&mut self, nodes: &[&iwr_core::views::VNode]) {
        let (_, _, cw, ch) = *self.canvas_rect.read();
        let cw = if cw > 0.0 { cw } else { 800.0 };
        let ch = if ch > 0.0 { ch } else { 600.0 };
        let (x1, y1) = nodes.iter().fold((f64::MAX, f64::MAX), |(x, y), n| (x.min(n.x), y.min(n.y)));
        let (x2, y2) = nodes.iter().fold((f64::MIN, f64::MIN), |(x, y), n| (x.max(n.x + n.w), y.max(n.y + n.h)));
        let (w, h) = ((x2 - x1).max(40.0), (y2 - y1).max(30.0));
        let biggest_text = (ch / 42.0).clamp(15.0, 22.0);
        let fit_k = self.view.read().k;
        let k = (0.85 * cw / w).min(0.85 * ch / h).min(biggest_text / 13.0).max(fit_k);
        self.view.write().k = k;
        self.center_on(x1, y1, w, h);
    }
}

/// Open every block on the path to the blocks inside `span`.
fn open_path(b: &iwr_core::model::Block, span: &Span, item: usize, ob: &mut std::collections::HashSet<String>) {
    for c in &b.children {
        let inside = c.span.file == span.file && c.span.line_start <= span.line_end && c.span.line_end >= span.line_start;
        if inside {
            let contains_whole = c.span.line_start <= span.line_start && c.span.line_end >= span.line_end;
            // open ancestors (blocks that contain the target), not the target itself
            if contains_whole && !(c.span.line_start == span.line_start && c.span.line_end == span.line_end) {
                ob.insert(format!("i{}/b{}", item, c.id));
            }
            open_path(c, span, item, ob);
        }
    }
}

/// The server's offline translation of `texts` into `lang` (the first call for a language sets up
/// its model: minutes, once).
async fn fetch_translations(lang: &str, texts: &[String]) -> Result<Vec<String>, String> {
    let r = gloo_net::http::Request::post(&format!("/api/translate/{lang}")).json(texts).map_err(|e| e.to_string())?.send().await.map_err(|e| e.to_string())?;
    if !r.ok() {
        return Err(r.text().await.unwrap_or_else(|_| r.status().to_string()));
    }
    r.json::<Vec<String>>().await.map_err(|e| e.to_string())
}

/// The language to speak `text` in: the codecast's, except Japanese text in an "English"
/// codecast (the built-in tutorial written in Japanese, played as written) gets a Japanese voice.
fn speech_lang(lang: &str, text: &str) -> String {
    let kana = text.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}'));
    if lang == "en" && kana { "ja".into() } else { lang.into() }
}

/// JS that sets the utterance `u` to speak `lang`, with a voice for it when the browser has one
/// (English keeps the browser's default voice). `names`: the main and the second voice, parts of
/// a voice name ([`State::tts_names`]); a voice of that language with it in its name is picked
/// first. `second`: a `sp:` line, said by the second voice, else by another voice of the
/// language, else by the same voice spoken higher.
pub fn voice_js(lang: &str, names: &(String, String), second: bool) -> String {
    let Some(l) = iwr_core::i18n::lang(lang) else { return String::new() };
    let js = |n: &str| serde_json::to_string(&n.to_lowercase()).unwrap_or_else(|_| "\"\"".into());
    let (name, name2) = (js(&names.0), js(&names.1));
    if l.code == "en" && name == "\"\"" && !second {
        return String::new();
    }
    format!(
        r#"{set_lang}
           try {{ const all = speechSynthesis.getVoices();
                  const vs = all.filter(v => v.lang.replace("_", "-").toLowerCase().startsWith("{code}"));
                  const find = (n) => n && vs.find(v => v.name.toLowerCase().includes(n));
                  let v = find({name}) || ("{code}" != "en" && vs[0]) || null;
                  if ({second}) {{
                    const cur = v || all.find(x => x.default) || vs[0];
                    const other = (x) => !cur || x.name != cur.name;
                    const w = find({name2}) || vs.find(x => other(x) && cur && x.lang == cur.lang) || vs.find(other);
                    if (w && other(w)) v = w; else u.pitch = 1.3;
                  }}
                  if (v) u.voice = v; }} catch (e) {{}}"#,
        set_lang = if l.code == "en" { String::new() } else { format!("u.lang = \"{}\";", l.speech) },
        code = l.code
    )
}

/// The browser's speech voices for `lang`, as (name, its language), waiting at most 2 s for
/// Chrome to fill the list.
pub async fn browser_voices(lang: &str) -> Vec<(String, String)> {
    let code = iwr_core::i18n::lang(lang).map(|l| l.code).unwrap_or("en");
    let mut ev = document::eval(&format!(
        r#"const send = () => {{ try {{ dioxus.send(speechSynthesis.getVoices().filter(v => v.lang.replace("_", "-").toLowerCase().startsWith("{code}")).map(v => [v.name, v.lang])); }} catch (e) {{ dioxus.send([]); }} }};
           try {{ if (speechSynthesis.getVoices().length) send(); else {{ speechSynthesis.addEventListener("voiceschanged", send, {{ once: true }}); setTimeout(send, 2000); }} }} catch (e) {{ send(); }}"#
    ));
    ev.recv::<Vec<(String, String)>>().await.unwrap_or_default()
}

/// Say a sample sentence with the main voice, or the second one (`second`), to hear a pick.
pub fn speak_sample(lang: &str, names: &(String, String), rate: f64, second: bool) {
    let text = match (iwr_core::voice::voice_lang(lang).filter(|l| l.code != "en"), second) {
        (Some(l), _) => l.sample,
        (None, false) => "We read the file line by line, because one line is one task.", // i18n: English voice sample (other languages use their own)
        (None, true) => "Why line by line, and not all at once?", // i18n: English voice sample
    };
    document::eval(&format!(
        r#"try {{ speechSynthesis.cancel(); }} catch (e) {{}}
           const u = new SpeechSynthesisUtterance({});
           u.rate = {rate:.2};
           {voice}
           setTimeout(() => speechSynthesis.speak(u), 60);"#,
        serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into()),
        voice = voice_js(lang, names, second)
    ));
}

async fn fetch_text(url: &str) -> Option<String> {
    let r = gloo_net::http::Request::get(url).send().await.ok()?;
    if !r.ok() {
        return None;
    }
    r.text().await.ok()
}

/// Try to load a script from the server (`/api/script`) or the static export (`codecast.md`).
/// Returns (text, external audio url, base url for relative `audio:` names, project glossary text).
pub async fn fetch_script(live: bool) -> Option<(String, Option<String>, String, Option<String>)> {
    if live {
        let t = fetch_text("/api/script").await?;
        let audio = gloo_net::http::RequestBuilder::new("/api/audio").method(gloo_net::http::Method::HEAD).send().await.ok().filter(|r| r.ok()).map(|_| "/api/audio".to_string());
        let glossary = fetch_text("/api/glossary").await;
        Some((t, audio, "/api/codecast/".into(), glossary))
    } else {
        // a topic's files are in its own folder of the export
        let base = crate::topics::static_base();
        let t = match fetch_text(&format!("{base}codecast.md")).await {
            Some(t) => t,
            None if base.is_empty() => fetch_text("script.txt").await?,
            None => return None,
        };
        // the `--audio` recording is the general codecast's
        let audio = if base.is_empty() { fetch_text("audio.txt").await.map(|a| a.trim().to_string()) } else { None };
        let glossary = fetch_text(&format!("{base}glossary.md")).await;
        Some((t, audio, format!("{base}codecast/"), glossary))
    }
}

/// Playback speeds offered for a recording.
const SPEEDS: [f64; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

#[component]
pub fn PlayerBar() -> Element {
    let mut state = use_context::<State>();
    let Some(s) = state.script.read().clone() else { return rsx! {} };
    let part_idx = *state.part_idx.read();
    let cue_idx = *state.cue_idx.read();
    let playing = *state.playing.read();
    let voice = *state.voice.read();
    let audio_url = state.effective_audio();
    let Some(part) = s.parts.get(part_idx) else { return rsx! {} };
    let Some(cue) = part.cues.get(cue_idx) else { return rsx! {} };
    let total = part.cues.len();
    // how far the voice is into the part, moving with the words inside a cue
    let pct = part.progress(cue_idx, *state.cue_frac.read()) * 100.0;
    let title = s.title.clone();
    // recordings play with 🎧, otherwise a voice reads at the TTS rate
    let (recorded, rate) = (voice == Voice::Audio, *state.tts_rate.read());
    let length = crate::generate::length(state.paced(s.duration(recorded, rate)));
    let say = cue.say.clone();
    // a `sp:` line: the second voice says it, the caption sits apart
    let second = cue.second();
    // an answer being shown brings its own popup, the cue's comes back after it
    let pop = match &*state.answering.read() { Some(q) => q.pop.clone(), None => cue.pop.clone() };
    // the cue whose popup the viewer closed; the next cue's popup shows again
    let mut pop_closed = use_signal(|| None::<(usize, usize)>);
    let n_parts = s.parts.len();
    let tour = *state.tour.read();
    let tts_info = state.tts_info.read().clone();
    let lang = state.lang.read().clone();
    let lang_info = state.lang_info.read().clone();
    let subtitle = state.subtitle();
    let sub_lang = state.sub_lang.read().clone();
    let locked = state.locked();
    // voices the browser offers, checked as soon as TTS is selected (None = not known yet)
    let mut tts_voices = use_signal(|| None::<usize>);
    use_effect(move || {
        if !state.uses_tts() {
            return;
        }
        spawn(async move {
            // Chrome fills the list asynchronously: wait for `voiceschanged`, at most 2 s
            let mut ev = document::eval(
                r#"const n = () => { try { return speechSynthesis.getVoices().length; } catch (e) { return 0; } };
                   if (n() > 0) { dioxus.send(n()); } else {
                     let done = false;
                     const fin = () => { if (!done) { done = true; dioxus.send(n()); } };
                     try { speechSynthesis.addEventListener("voiceschanged", fin); } catch (e) {}
                     setTimeout(fin, 2000);
                   }"#,
            );
            if let Ok(n) = ev.recv::<usize>().await {
                tts_voices.set(Some(n));
            }
        });
    });
    let tts_now = state.uses_tts();
    let has_recording = state.has_recording();
    let no_voice = tts_now && *tts_voices.read() == Some(0);
    let mut show_load = use_signal(|| false);
    let mut paste = use_signal(String::new);
    let answering = state.answering.read().clone();
    let questions = if answering.is_none() { state.questions() } else { vec![] };

    // ---- TTS: speak the current cue while playing; advance on end
    let gen = *state.tts_gen.read();
    use_effect(move || {
        let playing = *state.playing.read();
        let _ = *state.cue_idx.read();
        let _ = *state.part_idx.read();
        let _gen = *state.tts_gen.read();
        if !state.uses_tts() {
            return;
        }
        if !playing {
            if state.answering.read().is_none() {
                document::eval("try { speechSynthesis.cancel(); } catch (e) {}");
            }
            return;
        }
        let Some(cue) = state.current_cue() else { return };
        // the cue is spoken from its start: its chart markers fire again as the voice reaches them
        if *state.cue_frac.peek() != 0.0 {
            state.cue_frac.set(0.0);
        }
        let text = iwr_core::speech::spoken(&cue.say, &state.pronounce.peek());
        let rate = *state.tts_rate.peek();
        // A browser without a speech engine (e.g. snap Chromium, no voices) errors or "ends"
        // at once; advancing on that would race through the whole codecast in silence.
        let words = text.split_whitespace().count();
        let min_ms = (words as f64 * 60_000.0 / (400.0 * rate.max(0.1))) as u64;
        let js = format!(
            r#"try {{ speechSynthesis.cancel(); }} catch (e) {{}}
               let vs = [];
               try {{ vs = speechSynthesis.getVoices(); }} catch (e) {{}}
               const def = vs.find(v => v.default) || vs[0];
               dioxus.send("voices:" + vs.length + ":" + (def ? def.name + " (" + def.lang + ")" : "none"));
               const u = new SpeechSynthesisUtterance({});
               u.rate = {rate:.2};
               {voice}
               const t0 = performance.now();
               let iv = 0, seen = false;
               u.onstart = () => {{ dioxus.send("start"); {progress} }};
               u.onend = () => {{ clearInterval(iv); dioxus.send("end:" + Math.round(performance.now() - t0)); }};
               u.onerror = (e) => dioxus.send("error:" + e.error);
               try {{ speechSynthesis.resume(); speechSynthesis.speak(u); }} catch (e) {{ dioxus.send("error:" + e); }}
               "#,
            serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into()),
            voice = voice_js(&speech_lang(&state.lang.peek(), &text), &state.tts_names(), cue.second()),
            // how far the voice is (chart markers, progress bar): from word boundaries, else from the time spoken
            progress = format!(
                r#"const n = {n}, est = {est:.0};
                   u.onboundary = (e) => {{ seen = true; dioxus.send("b:" + e.charIndex / n); }};
                   iv = setInterval(() => {{ if (!seen) dioxus.send("b:" + Math.min(0.98, (performance.now() - t0) / est)); }}, 200);"#,
                n = text.encode_utf16().count().max(1),
                est = text.chars().count() as f64 * 1000.0 / (14.0 * rate.max(0.1))
            )
        );
        let my_gen = *state.tts_gen.peek();
        let cue_no = *state.cue_idx.peek() + 1;
        spawn(async move {
            let mut ev = document::eval(&js);
            let mut voices = String::from("?");
            state.tts_info.set(t::player::tts_asking(words, cue_no));
            while let Ok(msg) = ev.recv::<String>().await {
                if *state.tts_gen.peek() != my_gen {
                    return;
                }
                if let Some(v) = msg.strip_prefix("voices:") {
                    let (n, name) = v.split_once(':').unwrap_or((v, ""));
                    let n: usize = n.parse().unwrap_or(0);
                    voices = if n == 0 { t::player::tts_voices_none().into() } else { t::player::tts_voices(n, name) };
                    state.tts_info.set(t::player::tts_requested(cue_no, &voices));
                    continue;
                }
                if let Some(f) = msg.strip_prefix("b:").and_then(|f| f.parse::<f64>().ok()) {
                    if f > *state.cue_frac.peek() {
                        state.cue_frac.set(f.min(1.0));
                    }
                    continue;
                }
                if msg == "start" {
                    state.tts_info.set(t::player::tts_speaking(cue_no, &voices));
                    continue;
                }
                if !*state.playing.peek() {
                    return;
                }
                let ms = msg.strip_prefix("end:").and_then(|ms| ms.parse::<u64>().ok());
                let too_fast = ms.is_some_and(|ms| words >= 4 && ms < min_ms);
                let failed = msg.starts_with("error:") && !msg.ends_with("interrupted") && !msg.ends_with("canceled");
                if too_fast || failed {
                    state.playing.set(false);
                    state.cue_frac.set(1.0);
                    let why = if failed { msg.clone() } else { t::player::tts_too_fast(words, ms.unwrap_or(0)) };
                    state.tts_info.set(t::player::tts_failed(cue_no, &why, &voices));
                    return;
                }
                state.cue_frac.set(1.0);
                state.tts_info.set(match ms {
                    Some(ms) => t::player::tts_done(cue_no, format!("{:.1}", ms as f64 / 1000.0), &voices),
                    None => t::player::tts_other(cue_no, &msg, &voices),
                });
                gloo_timers::future::sleep(std::time::Duration::from_millis(350)).await;
                if *state.tts_gen.peek() == my_gen && *state.playing.peek() && !state.advance() {
                    state.playing.set(false);
                }
                return;
            }
        });
    });
    let _ = gen;

    // ---- Answer: speak it (unless reading silently); when it ends, resume the codecast
    use_effect(move || {
        let Some(q) = state.answering.read().clone() else { return };
        if *state.voice.peek() == Voice::Read {
            return;
        }
        let pron = state.pronounce.peek().clone();
        let (ask, answer) = (iwr_core::speech::spoken(&q.ask, &pron), iwr_core::speech::spoken(&q.answer, &pron));
        let rate = *state.tts_rate.peek();
        let lang = state.lang.peek().clone();
        let cfg = state.tts_names();
        // the second voice asks, the main voice answers
        let js = format!(
            r#"try {{ speechSynthesis.cancel(); }} catch (e) {{}}
               const q = new SpeechSynthesisUtterance({ask});
               q.rate = {rate:.2};
               {{ const u = q; {voice2} }}
               const u = new SpeechSynthesisUtterance({answer});
               u.rate = {rate:.2};
               {voice}
               u.onend = () => dioxus.send("end");
               u.onerror = (e) => dioxus.send("error:" + e.error);
               setTimeout(() => {{ speechSynthesis.speak(q); speechSynthesis.speak(u); }}, 60);
               "#,
            ask = serde_json::to_string(&ask).unwrap_or_else(|_| "\"\"".into()),
            answer = serde_json::to_string(&answer).unwrap_or_else(|_| "\"\"".into()),
            voice2 = voice_js(&speech_lang(&lang, &ask), &cfg, true),
            voice = voice_js(&speech_lang(&lang, &answer), &cfg, false)
        );
        let my_gen = *state.tts_gen.peek();
        spawn(async move {
            let mut ev = document::eval(&js);
            if let Ok(msg) = ev.recv::<String>().await {
                if *state.tts_gen.peek() != my_gen || state.answering.peek().is_none() {
                    return;
                }
                if msg == "end" {
                    gloo_timers::future::sleep(std::time::Duration::from_millis(600)).await;
                    if *state.tts_gen.peek() == my_gen && state.answering.peek().is_some() {
                        state.finish_answer();
                    }
                }
            }
        });
    });

    // ---- Audio: follow the recording's time
    use_effect(move || {
        let voice = *state.voice.read();
        let url = state.effective_audio();
        if voice != Voice::Audio || url.is_none() {
            return;
        }
        spawn(async move {
            // wait for the element, then stream currentTime; keep playing when the tour comes
            // here from a part spoken by TTS
            let play = if *state.playing.peek() { "a.play().catch(() => {});" } else { "" };
            // render mode: only `codecast video` moves the time, the element stays still
            let follow = if *state.render.peek() { "" } else { "a.ontimeupdate = () => dioxus.send(a.currentTime);" };
            let mut ev = document::eval(&format!(
                r#"const wait = () => new Promise(r => {{ const f = () => {{ const a = document.getElementById('iwr-audio'); if (a) r(a); else setTimeout(f, 100); }}; f(); }});
                   const a = await wait();
                   {play}
                   window.__codecastTime = (t) => dioxus.send(t);
                   {follow}
                   a.onplay = () => dioxus.send(-1);
                   a.onpause = () => dioxus.send(-2);
                   a.onended = () => dioxus.send(-3);"#
            ));
            loop {
                match ev.recv::<f64>().await {
                    Ok(t) if t == -1.0 => {
                        let was = *state.playing.peek();
                        state.playing.set(true);
                        if !was {
                            state.take_stage();
                        }
                    }
                    Ok(t) if t == -2.0 => state.playing.set(false),
                    Ok(t) if t == -3.0 => {
                        // end of a per-part recording: continue with the next part when touring
                        let n = state.script.peek().as_ref().map(|s| s.parts.len()).unwrap_or(0);
                        let part = *state.part_idx.peek();
                        if state.part_has_audio() && *state.tour.peek() && part + 1 < n {
                            state.goto_part(part + 1);
                            if state.part_has_audio() {
                                document::eval("setTimeout(() => { const a = document.getElementById('iwr-audio'); if (a) { a.currentTime = 0; a.play().catch(() => {}); } }, 150);");
                                continue;
                            }
                            if state.uses_tts() {
                                // no recording for that part: TTS speaks it
                                state.playing.set(true);
                                break;
                            }
                        }
                        state.playing.set(false);
                    }
                    Ok(t) => {
                        // cue with the largest start time <= t: inside this part when it has its own
                        // recording, else across every part that shares the script's recording
                        let Some(s) = state.script.read().clone() else { break };
                        let own = state.part_has_audio();
                        let cur_part = *state.part_idx.peek();
                        let mut best: Option<(usize, usize)> = None;
                        let mut best_t = -1.0;
                        for (pi, p) in s.parts.iter().enumerate() {
                            if (own && pi != cur_part) || (!own && p.audio.is_some()) {
                                continue;
                            }
                            for (ci, c) in p.cues.iter().enumerate() {
                                if let Some(ct) = c.t {
                                    if ct <= t && ct >= best_t {
                                        best_t = ct;
                                        best = Some((pi, ci));
                                    }
                                }
                            }
                        }
                        if let Some((pi, ci)) = best {
                            if pi != *state.part_idx.peek() || ci != *state.cue_idx.peek() {
                                state.part_idx.set(pi);
                                state.cue_idx.set(ci);
                                state.apply_cue();
                            }
                            // how far into the cue: up to the next cue's start, or an estimate of its length
                            let cues = &s.parts[pi].cues;
                            let end = cues.get(ci + 1).and_then(|c| c.t).unwrap_or(best_t + cues[ci].say.chars().count() as f64 / 14.0);
                            let f = ((t - best_t) / (end - best_t).max(0.1)).clamp(0.0, 1.0);
                            if (f - *state.cue_frac.peek()).abs() > 0.01 {
                                state.cue_frac.set(f);
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    });

    // ---- Audio: play at the chosen speed. The cues follow the recording's time, so they keep up.
    // `defaultPlaybackRate` too: the element falls back to it when the next part's file loads.
    let speed = *state.speed.read();
    use_effect(move || {
        let (voice, url, speed) = (*state.voice.read(), state.effective_audio(), state.pace());
        if voice != Voice::Audio || url.is_none() {
            return;
        }
        document::eval(&format!(
            r#"let tries = 0;
               const f = () => {{
                 const a = document.getElementById('iwr-audio');
                 if (a) {{ a.defaultPlaybackRate = {speed:.2}; a.playbackRate = {speed:.2}; }} else if (tries++ < 50) setTimeout(f, 100);
               }};
               f();"#
        ));
    });

    // a video with subtitles in another language shows them alone, in place of the caption
    let sub_only = *state.render.read() && subtitle.is_some();
    rsx! {
        div { class: if sub_only { "guide subonly" } else { "guide" },
            if !pop.is_empty() && pop_closed() != Some((part_idx, cue_idx)) {
                div { class: "pop", key: "{part_idx}-{cue_idx}-{answering.is_some()}", title: t::player::tip_pop(),
                    button { class: "x", title: t::player::close(), onclick: move |_| pop_closed.set(Some((part_idx, cue_idx))), "✕" }
                    for l in pop.iter().cloned() {
                        div { class: "pop-row",
                            // a row with backticks is markdown; a bare row is a path, endpoint or command
                            if l.contains('`') { Markdown { text: l } } else { code { "{l}" } }
                        }
                    }
                }
            }
            div { class: "ctl",
                div { class: "row",
                    button { onclick: move |_| { state.tts_gen += 1; state.step(-1); }, disabled: cue_idx == 0, "◀" }
                    button { class: if playing { "active" } else { "" }, onclick: move |_| {
                        let p = *state.playing.read();
                        state.tts_gen += 1;
                        if *state.voice.read() == Voice::Audio && !state.uses_tts() {
                            // the recording drives `playing` through its own events
                            document::eval(if p { "const a = document.getElementById('iwr-audio'); if (a) a.pause();" } else { "const a = document.getElementById('iwr-audio'); if (a) a.play().catch(() => {});" });
                        } else {
                            state.playing.set(!p);
                            if !p {
                                state.take_stage();
                            }
                        }
                    }, { if playing { t::player::pause() } else { t::player::play() } } }
                    button { onclick: move |_| { state.tts_gen += 1; state.step(1); }, disabled: cue_idx + 1 >= total, "▶|" }
                }
                div { class: "status", {t::player::progress(cue_idx + 1, total, part_idx + 1, n_parts)} }
                div { class: "progress", div { style: "width:{pct:.1}%" } }
                if no_voice {
                    div { class: "status", style: "white-space:normal; overflow-wrap:anywhere; color:#e5484d; font-weight:600",
                        {t::player::no_tts_voice()}
                    }
                }
                if tts_now && !tts_info.is_empty() && !(no_voice && tts_info.starts_with('⚠')) {
                    div { class: "status", style: if tts_info.starts_with('⚠') { "white-space:normal; overflow-wrap:anywhere; color:#e5484d; font-weight:600" } else { "white-space:normal; overflow-wrap:anywhere" },
                        title: t::player::tip_tts_status(), "🔊 {tts_info}" }
                }
                div { class: "row",
                    select { class: "theme-select", "data-spot": "voice", disabled: locked, value: match voice { Voice::Tts => "tts", Voice::Audio => "audio", Voice::Read => "read" },
                        onchange: move |e| { state.tts_gen += 1; state.playing.set(false); state.voice.set(match e.value().as_str() { "audio" => Voice::Audio, "read" => Voice::Read, _ => Voice::Tts }); state.save_settings(); },
                        // `selected` per option: the recording option comes and goes (language, loading)
                        option { value: "tts", selected: voice == Voice::Tts, {t::player::voice_tts()} }
                        if has_recording { option { value: "audio", selected: voice == Voice::Audio, {t::player::voice_audio()} } }
                        option { value: "read", selected: voice == Voice::Read, {t::player::voice_read()} }
                    }
                    select { class: "theme-select", "data-spot": "lang", disabled: locked, value: "{lang}", title: t::player::tip_codecast_lang(),
                        onchange: move |e| { state.set_lang(&e.value()); state.save_settings(); },
                        for l in iwr_core::i18n::LANGS {
                            option { value: l.code, "{l.name}" }
                        }
                    }
                }
                div { class: "row", crate::subtitles::SubPicker { full: false } }
                VoicePicker {}
                if !lang_info.is_empty() {
                    div { class: "status", style: if lang_info.starts_with('⚠') { "white-space:normal; overflow-wrap:anywhere; color:#e5484d; font-weight:600" } else { "white-space:normal; overflow-wrap:anywhere" }, "🌐 {lang_info}" }
                }
                div { class: "row",
                    label { class: "status", style: "display:flex; gap:4px; align-items:center; cursor:pointer", title: t::player::tip_tour(),
                        input { r#type: "checkbox", checked: tour, onchange: move |e| { state.tour.set(e.checked()); state.save_settings(); } }
                        {t::player::tour()}
                    }
                }
                div { class: "row",
                    button { class: "small", "data-spot": "plan", title: t::player::tip_plan(), onclick: move |_| { state.close_pages(); state.set_mode(Mode::Plan); }, {t::player::plan()} }
                    button { class: "small", onclick: move |_| { let v = *show_load.read(); show_load.set(!v); }, {t::player::load()} }
                    button { class: "small", onclick: move |_| state.stop_script(), {t::player::close_player()} }
                }
            }
            div { class: "body",
                div { class: "parts",
                    span { class: "status cast-title", "{title} · " span { title: t::player::tip_length(), "{length}" } " · " }
                    for (i, p) in s.parts.iter().enumerate() {
                        { let name = p.name.clone(); let tip = format!("{} · {}", t::player::cues(p.cues.len()), crate::generate::length(state.paced(p.duration(recorded, rate)))); rsx! {
                            button { class: if i == part_idx { "small active" } else { "small" }, title: "{tip}", onclick: move |_| state.goto_part(i), "{name}" }
                        } }
                    }
                    if n_parts > 1 && cue_idx + 1 >= total && part_idx + 1 < n_parts {
                        button { class: "small", onclick: move |_| state.goto_part(part_idx + 1), {t::player::next_part()} }
                    }
                }
                if voice == Voice::Audio {
                    if let Some(u) = &audio_url {
                        div { class: "audio-row",
                            audio { id: "iwr-audio", controls: true, src: "{u}" }
                            select { class: "theme-select", title: t::player::tip_speed(), value: "{speed}",
                                onchange: move |e| { if let Ok(v) = e.value().parse::<f64>() { state.speed.set(v.clamp(0.5, 2.0)); state.save_settings(); } },
                                for v in SPEEDS {
                                    option { value: "{v}", selected: v == speed, "{v}×" }
                                }
                            }
                        }
                    }
                }
                div { class: if second { "say second" } else { "say" }, Markdown { text: say } }
                if let Some(sub) = subtitle {
                    div { class: "say sub", lang: "{sub_lang}", title: t::player::tip_subtitle(), Markdown { text: sub } }
                }
                if let Some(q) = answering.clone() {
                    div { class: "answer",
                        div { class: "q",
                            Icon { name: "question", size: 14 }
                            "{q.ask}"
                            if q.term.is_some() { span { class: "src", {t::player::glossary()} } }
                            div { class: "spacer" }
                            button { class: "small", title: t::player::tip_back(), onclick: move |_| state.finish_answer(), {if *state.resume_after_answer.read() { t::player::resume() } else { t::player::got_it() }} }
                        }
                        Markdown { text: q.answer.clone() }
                    }
                } else if !questions.is_empty() {
                    div { class: "qs",
                        span { class: "lbl", {t::player::ask()} }
                        for q in questions.iter().cloned() {
                            { let own = q.term.is_none(); let ask = q.ask.clone(); rsx! {
                                button { class: if own { "own" } else { "" }, title: if own { t::player::tip_own_question() } else { t::player::tip_glossary_question() }, onclick: move |_| state.ask(q.clone()), "{ask}" }
                            } }
                        }
                    }
                }
                if show_load() {
                    div { class: "loader",
                        div { class: "status", {t::player::loader_help()} }
                        textarea { rows: 5, placeholder: "# Title\n## Part\n@ flow:crate::run\n! crate::run/b1\nSpoken sentence…", value: "{paste}", oninput: move |e| paste.set(e.value()) }
                        div { class: "row",
                            input { r#type: "file", accept: ".md,.txt,.script", onchange: move |e| {
                                let files = e.files();
                                spawn(async move {
                                    if let Some(f) = files.first() {
                                        if let Ok(t) = f.read_string().await { paste.set(t); }
                                    }
                                });
                            } }
                            input { r#type: "file", accept: "audio/*", onchange: move |e| {
                                let files = e.files();
                                spawn(async move {
                                    if let Some(f) = files.first() {
                                        if let Ok(bytes) = f.read_bytes().await {
                                            // hand the bytes to the browser as an object URL
                                            let b64 = crate::icons::base64(&bytes);
                                            let mime = if f.name().ends_with(".wav") { "audio/wav" } else if f.name().ends_with(".ogg") { "audio/ogg" } else { "audio/mpeg" };
                                            state.audio_url.set(Some(format!("data:{};base64,{}", mime, b64)));
                                            state.voice.set(Voice::Audio);
                                        }
                                    }
                                });
                            } }
                            button { class: "small", onclick: move |_| {
                                let t = paste.read().clone();
                                if !t.trim().is_empty() {
                                    state.load_script(script::parse(&t));
                                    show_load.set(false);
                                }
                            }, {t::player::use_script()} }
                        }
                    }
                }
            }
        }
    }
}

/// The plan page (`@ plan`, or the *plan* button): the codecast's parts in order, one line each,
/// the current one marked. Clicking a part plays it from its first cue.
#[component]
pub fn PlanPage() -> Element {
    let mut state = use_context::<State>();
    let has_topics = state.has_topics();
    let Some(s) = state.script.read().clone() else {
        // topics and no general codecast: the topics are the plan
        if has_topics {
            return rsx! {
                div { class: "plan",
                    div { class: "wrap",
                        h2 { Icon { name: "plan".to_string(), size: 22 } {t::topics::heading()} }
                        p { class: "intro", {t::topics::only()} }
                        crate::topics::TopicCards {}
                    }
                }
            };
        }
        return rsx! { div { class: "plan", div { class: "wrap", p { class: "intro", {t::player::plan_page_none()} } } } };
    };
    let offer_topics = has_topics && state.plays_own();
    let cur = *state.part_idx.read();
    let n_parts = s.parts.len();
    let total = s.cue_count();
    let (recorded, rate) = (*state.voice.read() == Voice::Audio, *state.tts_rate.read());
    let length = crate::generate::length(state.paced(s.duration(recorded, rate)));
    // `! 2-9` on the plan page: those parts glow, the others step back
    let lit: Vec<usize> = state.hl_ids.read().iter().filter_map(|r| script::plan_parts(r, n_parts)).flatten().collect();
    use_effect(move || {
        // the middle of the lit group, so a whole range comes into view
        let n = state.script.read().as_ref().map(|s| s.parts.len()).unwrap_or(0);
        let lit: Vec<usize> = state.hl_ids.read().iter().filter_map(|r| script::plan_parts(r, n)).flatten().collect();
        if let Some(mid) = lit.get(lit.len() / 2) {
            state.scroll_to(&format!("plan-part-{mid}"));
        }
    });
    let any_lit = !lit.is_empty();
    rsx! {
        div { class: if any_lit { "plan lighting" } else { "plan" },
            div { class: "wrap",
                h2 { Icon { name: "plan".to_string(), size: 22 } "{s.title}" }
                p { class: "intro",
                    if let Some(i) = &s.summary { "{i} · " }
                    span { title: t::player::tip_length(), {t::player::plan_page_intro(t::player::parts(n_parts), t::player::cues(total), &length)} }
                }
                ol {
                    for (i, p) in s.parts.iter().enumerate() {
                        {
                            let first = p.cues.first().map(|c| c.say.clone()).unwrap_or_default();
                            let summary = p.summary.clone().unwrap_or_else(|| iwr_core::shorten(&script::plain(&first), 140));
                            let nq: usize = p.cues.iter().map(|c| c.questions.len()).sum();
                            let mut meta = format!("{} · {}", t::player::cues(p.cues.len()), crate::generate::length(state.paced(p.duration(recorded, rate))));
                            if nq > 0 {
                                meta.push_str(&format!(" · {}", t::player::questions(nq)));
                            }
                            if !p.diagrams.is_empty() {
                                meta.push_str(&format!(" · {}", t::player::plan_page_diagram()));
                            }
                            let mut class = if i == cur { "cur" } else if i < cur { "done" } else { "" }.to_string();
                            if lit.contains(&i) {
                                class.push_str(" lit");
                            }
                            rsx! {
                                li { key: "{i}", id: "plan-part-{i}", class: "{class}",
                                    onclick: move |_| { state.tts_gen += 1; state.goto_part(i); },
                                    div { class: "num", "{i + 1}" }
                                    div {
                                        div { class: "name", "{p.name}" }
                                        div { class: "sum", "{summary}" }
                                    }
                                    div { class: "meta", "{meta}" }
                                }
                            }
                        }
                    }
                }
                if offer_topics {
                    h3 { class: "topics-h", {t::topics::heading()} }
                    p { class: "topics-intro", {t::topics::intro()} }
                    crate::topics::TopicCards {}
                }
            }
        }
    }
}

/// Video render mode: the part's title card (the codecast's title, the part's number and name,
/// its plan line) over the whole picture while `codecast video --card` films a part's first
/// seconds; hidden, it fades out over the stage.
#[component]
pub fn RenderCard() -> Element {
    let state = use_context::<State>();
    let on = *state.render_card.read();
    let Some(s) = state.script.read().clone() else { return rsx! {} };
    let i = *state.part_idx.read();
    let Some(p) = s.parts.get(i) else { return rsx! {} };
    rsx! {
        div { class: if on { "render-card on" } else { "render-card" },
            if !s.title.is_empty() {
                div { class: "rc-cast", "{s.title}" }
            }
            div { class: "rc-num", "{i + 1} / {s.parts.len()}" }
            div { class: "rc-name", "{p.name}" }
            if let Some(sum) = &p.summary {
                div { class: "rc-sum", "{sum}" }
            }
        }
    }
}

/// A voice's round avatar: its initial on a colour of its own (`♪` for a recording not by a Kokoro voice).
#[component]
fn Avatar(id: String, #[props(default = 26)] size: u32) -> Element {
    let (name, _) = iwr_core::voice::voice_label(&id);
    let letter = if id.is_empty() { "♪".to_string() } else { name.chars().next().map(String::from).unwrap_or_default() };
    let h = crate::generate::hue(&id);
    rsx! { span { class: "vavatar", style: "--h:{h}; width:{size}px; height:{size}px; font-size:{size * 45 / 100}px", "{letter}" } }
}

/// The recorded voice that plays, as a chip; a click lists every voice that recorded this
/// codecast in the current language, with how many parts each covers.
#[component]
fn VoicePicker() -> Element {
    let mut state = use_context::<State>();
    let mut open = use_signal(|| false);
    let Some(s) = state.script.read().clone() else { return rsx! {} };
    let lang = state.lang.read().clone();
    let _ = state.rec_voice.read();
    let voices = iwr_core::i18n::recorded_voices(&s, &lang);
    // one recording with no voice named: nothing to pick
    if voices.is_empty() || (voices.len() == 1 && voices[0].0.is_empty()) {
        return rsx! {};
    }
    let cur = state.recording_voice(&s, &lang);
    let audio_on = *state.voice.read() == Voice::Audio;
    let n = s.parts.len();
    let label = |id: &str| if id.is_empty() { t::player::voice_original().to_string() } else { iwr_core::voice::voice_label(id).0 };
    let cur_name = label(&cur);
    // parts the voice has no up-to-date recording of: browser TTS speaks them
    let missing = |id: &str| -> Vec<String> { iwr_core::i18n::missing_parts(&s, &lang, id).into_iter().map(|i| s.parts[i].name.clone()).collect() };
    let names = |m: &[String]| if m.len() > 3 { t::player::voice_more(m[..3].join(", "), m.len() - 3) } else { m.join(", ") };
    let cur_missing = missing(&cur);
    let chip_tip = if cur_missing.is_empty() {
        t::player::voice_pick(voices.len())
    } else {
        t::player::voice_missing(n, &cur_name, cur_missing.len(), names(&cur_missing), voices.len())
    };
    rsx! {
        div { class: "vpick",
            button { class: if audio_on { "vchip on" } else { "vchip" }, title: "{chip_tip}",
                onclick: move |_| { let v = *open.read(); open.set(!v); },
                Avatar { id: cur.clone() }
                span { class: "vlabel",
                    small { {if audio_on { t::player::voice_recorded() } else { t::player::voice_off() }} }
                    b { "{cur_name}" }
                }
                if audio_on && !cur_missing.is_empty() {
                    span { class: "vwarn", "⚠ {n - cur_missing.len()}/{n}" }
                }
                span { class: "caret", if *open.read() { "▴" } else { "▾" } }
            }
            if *open.read() {
                div { class: "vpop-shade", onclick: move |_| open.set(false) }
                div { class: "vpop",
                    div { class: "vpop-head", span { {t::player::voice_recorded_voices()} } em { "{voices.len()}" } }
                    for (id, count) in voices.iter().cloned() {
                        { let sel = audio_on && id == cur;
                          let name = label(&id);
                          let (_, female) = iwr_core::voice::voice_label(&id);
                          let about = if id.is_empty() { t::player::voice_own_recording().to_string() } else { format!("{} {}", if female { "♀" } else { "♂" }, crate::generate::accent(&id)) };
                          let featured = iwr_core::voice::FEATURED.contains(&id.as_str());
                          let pct = count * 100 / n.max(1);
                          let gaps = missing(&id);
                          let gap_text = names(&gaps);
                          rsx! {
                            button { class: match (sel, gaps.is_empty()) { (true, true) => "vopt sel", (true, false) => "vopt sel partial", (false, true) => "vopt", (false, false) => "vopt partial" },
                                title: if gaps.is_empty() { String::new() } else { t::player::voice_gaps(gaps.join(", ")) },
                                onclick: move |_| { state.set_rec_voice(&id); open.set(false); },
                                Avatar { id: id.clone(), size: 34 }
                                span { class: "vtext",
                                    b { "{name}" if featured { span { class: "star", "★" } } }
                                    span { "{about}" }
                                    if !gaps.is_empty() {
                                        span { class: "vmiss", {t::player::voice_tts_for(&gap_text)} }
                                    }
                                    span { class: "vcover", i { style: "width:{pct}%" } }
                                }
                                span { class: "vcount", "{count}/{n}" small { {t::player::voice_parts_unit()} } }
                                span { class: "vcheck", if sel { "✓" } }
                            }
                        } }
                    }
                    div { class: "vpop-foot",
                        button { class: if *state.voice.read() == Voice::Tts { "sel" } else { "" }, onclick: move |_| { state.tts_gen += 1; state.playing.set(false); state.voice.set(Voice::Tts); state.save_settings(); open.set(false); }, {t::player::voice_browser()} }
                        button { class: if *state.voice.read() == Voice::Read { "sel" } else { "" }, onclick: move |_| { state.tts_gen += 1; state.playing.set(false); state.voice.set(Voice::Read); state.save_settings(); open.set(false); }, {t::player::voice_read()} }
                    }
                }
            }
        }
    }
}
