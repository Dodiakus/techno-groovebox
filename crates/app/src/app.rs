//! App state and behaviour: what buttons, pads, knobs and the mouse do.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use controller::{Control, Event, Kind, Mapper, Profile, classify, led_message};
use eframe::egui;
use engine::{Command, MAX_PARAMS, Project, STEPS, SoundEngine, Step, TRACKS, TrackKind, TrackSound, presets_for};
use midi_io::MidiMessage;

use crate::audio::AudioOut;
use crate::files;
use crate::midi::ControllerLink;
use crate::presets::{self, UserPreset};
use crate::wizard::Wizard;

/// Notes for the right-deck pads in live mode (A minor from A1).
pub const LIVE_NOTES: [u8; 8] = [33, 35, 36, 38, 40, 41, 43, 45];
/// Jog ticks needed to move the track selection by one.
const JOG_TICKS: i32 = 12;
/// Jog ticks per semitone when editing a note.
const NOTE_TICKS: i32 = 6;
/// Jog ticks needed to move the knob highlight by one.
const KNOB_SELECT_TICKS: i32 = 12;
/// Jog ticks per option on choice knobs (wave, chord, ...).
const CHOICE_TICKS: i32 = 10;
/// Knob change per jog tick when touching the top plate.
const KNOB_STEP: f32 = 0.004;
/// Knobs in the track strip after the engine knobs: level, pan, drive, filter, delay, reverb.
pub const TRACK_KNOBS: usize = 6;
pub const TRACK_KNOB_NAMES: [&str; TRACK_KNOBS] = ["Level", "Pan", "Drive", "Filter", "Delay", "Reverb"];
pub const BASS: usize = 6;

/// Animation state for the UI (trigger flashes, meters, scope).
pub struct Motion {
    /// `ctx.input().time` of each track's last trigger.
    pub flash: [f64; TRACKS],
    seen: [u32; TRACKS],
    pub meters: [f32; TRACKS],
    pub out: [f32; 2],
    pub scope: Vec<f32>,
    last: f64,
}

impl Motion {
    fn new() -> Self {
        Self {
            flash: [-10.0; TRACKS],
            seen: [0; TRACKS],
            meters: [0.0; TRACKS],
            out: [0.0; 2],
            scope: vec![0.0; 1024],
            last: 0.0,
        }
    }

    /// Flash brightness for a track, 1 right after a hit fading to 0.
    pub fn flash(&self, track: usize, now: f64, length: f64) -> f32 {
        let age = now - self.flash[track];
        if (0.0..length).contains(&age) { (1.0 - age / length).powi(2) as f32 } else { 0.0 }
    }
}

/// "Learn from controller" in progress: collects what the next control sends.
pub struct Learn {
    pub target: String,
    pub label: String,
    pub button: bool,
    msgs: Vec<MidiMessage>,
    last: Option<Instant>,
    released: bool,
}

/// The saved setup of a controller (the DDJ-200 setup made by the first
/// version is picked up from its old file).
fn load_device_profile(device: &str) -> Option<Profile> {
    let path = files::device_profile_path(device);
    if let Ok(p) = Profile::load(&path) {
        return Some(p);
    }
    if device.to_lowercase().contains("ddj-200")
        && let Ok(p) = Profile::load(&files::legacy_profile_path())
    {
        let _ = p.save(&path);
        return Some(p);
    }
    None
}

pub struct GrooveApp {
    pub project: Project,
    /// The project as last saved / opened (for the "unsaved" star).
    pub saved: Project,
    sent: Option<Project>,
    pub file: Option<PathBuf>,
    pub selected: usize,
    /// Step being edited (velocity / note) on the selected track.
    pub focus: Option<usize>,
    pub live: bool,
    pub audio: Option<AudioOut>,
    pub audio_error: Option<String>,
    pub link: ControllerLink,
    pub profile: Option<Profile>,
    mapper: Mapper,
    pub wizard: Option<Wizard>,
    pub user_presets: Vec<UserPreset>,
    /// Name being typed in the "Save preset" dialog.
    pub preset_dialog: Option<String>,
    /// The manual window, when open.
    pub manual: Option<crate::manual::Manual>,
    pub motion: Motion,
    shift: bool,
    jog: [i32; 2],
    /// Sound knob the right jog wheel points at (engine knobs, then the track strip).
    pub knob_focus: usize,
    /// Set when the jog moved the highlight, so the UI can scroll to it.
    pub knob_focus_moved: bool,
    jog2_touched: bool,
    jog2_touch_seen: bool,
    select_ticks: i32,
    choice_ticks: i32,
    taps: Vec<Instant>,
    rng: u32,
    pub toast: Option<(String, Instant)>,
    pub monitor: VecDeque<String>,
    pub show_monitor: bool,
    leds: HashMap<String, bool>,
    was_connected: bool,
    autosaved: Project,
    last_autosave: Instant,
    xfader_side: Option<usize>,
    title: String,
    /// Developer screenshot mode (see `snapshot.rs`); never set in normal use.
    snapshot: Option<crate::snapshot::Snapshot>,
    /// Device the loaded `profile` belongs to.
    profile_device: Option<String>,
    /// MIDI learn in progress.
    pub learning: Option<Learn>,
    /// Write controller setups to disk (off in tests).
    persist_profiles: bool,
}

impl GrooveApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        crate::ui::apply_theme(ctx);
        // TG_SNAPSHOT_STARTER=1 (pictures for the README): the song a new user sees.
        let starter = std::env::var_os("TG_SNAPSHOT").is_some() && std::env::var("TG_SNAPSHOT_STARTER").is_ok_and(|v| v == "1");
        let project = if starter {
            Project::starter()
        } else {
            files::load_project(&files::autosave_path()).unwrap_or_else(|_| Project::starter())
        };
        // The controller's setup is loaded when it connects (see `sync_profile`).
        let mut app = Self::build(ctx, project, None, presets::load());
        app.link.set_preferred(files::Settings::load().midi_device);
        app.persist_profiles = true;
        app.snapshot = crate::snapshot::Snapshot::from_env();
        if let Some(t) = app.snapshot.as_ref().and_then(|s| s.track) {
            app.select_track(t);
        }
        if let Some(k) = app.snapshot.as_ref().and_then(|s| s.knob) {
            app.knob_focus = k;
        }
        if let Some(page) = app.snapshot.as_ref().and_then(|s| s.manual) {
            app.open_manual(crate::manual::Page::from_index(page));
        }
        if app.snapshot.is_some() {
            // Pictures show the DDJ-200 setup (read only) instead of the "not set up" banner.
            app.profile = Profile::load(&files::device_profile_path("DDJ-200"))
                .or_else(|_| Profile::load(&files::legacy_profile_path()))
                .ok();
            if app.snapshot.as_ref().is_some_and(|s| s.learn) {
                let cutoff = engine::sound::synth::CUTOFF;
                app.learning = Some(Learn {
                    target: format!("t{}.p{cutoff}", app.selected),
                    label: format!("{} Cutoff", engine::TrackKind::ALL[app.selected].name()),
                    button: false,
                    msgs: Vec::new(),
                    last: None,
                    released: false,
                });
            }
        }
        app.restart_audio();
        if app.snapshot.as_ref().is_some_and(|s| s.play) {
            if let Some(a) = &app.audio {
                a.set_muted(true);
            }
            app.send(Command::Play);
        }
        app
    }

    /// The app state without audio or files (also used by tests).
    fn build(ctx: &egui::Context, project: Project, profile: Option<Profile>, user_presets: Vec<UserPreset>) -> Self {
        let mapper = profile.as_ref().map(Mapper::new).unwrap_or_default();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1)
            | 1;
        Self {
            project,
            saved: project,
            sent: None,
            file: None,
            selected: 0,
            focus: None,
            live: false,
            audio: None,
            audio_error: None,
            link: ControllerLink::new(ctx.clone(), None),
            profile_device: None,
            learning: None,
            persist_profiles: false,
            profile,
            mapper,
            wizard: None,
            user_presets,
            preset_dialog: None,
            manual: None,
            motion: Motion::new(),
            shift: false,
            jog: [0; 2],
            knob_focus: 0,
            knob_focus_moved: false,
            jog2_touched: false,
            jog2_touch_seen: false,
            select_ticks: 0,
            choice_ticks: 0,
            taps: Vec::new(),
            rng: seed,
            toast: None,
            monitor: VecDeque::new(),
            show_monitor: false,
            leds: HashMap::new(),
            was_connected: false,
            autosaved: project,
            last_autosave: Instant::now(),
            xfader_side: None,
            title: String::new(),
            snapshot: None,
        }
    }

    // ---- transport & editing ------------------------------------------------

    pub fn playing(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| a.status.playing())
    }

    fn send(&mut self, cmd: Command) {
        if let Some(a) = &mut self.audio {
            a.send(cmd);
        }
    }

    pub fn toggle_play(&mut self) {
        if self.playing() { self.stop() } else { self.send(Command::Play) }
    }

    pub fn stop(&mut self) {
        self.send(Command::Stop);
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn toggle_step(&mut self, track: usize, step: usize) {
        let pattern = self.project.active_pattern;
        let s = &mut self.project.patterns[pattern].steps[track][step];
        s.on = !s.on;
        self.selected = track;
        self.focus = Some(step);
    }

    pub fn select_track(&mut self, track: usize) {
        self.selected = track.min(TRACKS - 1);
    }

    pub fn sound(&self) -> &TrackSound {
        self.project.sound(self.selected)
    }

    pub fn sound_mut(&mut self) -> &mut TrackSound {
        self.project.sound_mut(self.selected)
    }

    pub fn preview(&mut self, track: usize, velocity: u8, note: u8) {
        // Make sure the engine has the latest sound before it plays.
        self.sync_engine();
        self.send(Command::Trigger { track: track as u8, velocity, note });
    }

    pub fn preview_selected(&mut self) {
        let note = self.focused_step().map(|s| s.note).unwrap_or(if self.selected == 7 { 33 } else { 36 });
        self.preview(self.selected, 110, note);
    }

    pub fn focused_step(&self) -> Option<Step> {
        self.focus.map(|f| self.project.patterns[self.project.active_pattern].steps[self.selected][f])
    }

    pub fn focused_step_mut(&mut self) -> Option<&mut Step> {
        let (p, t) = (self.project.active_pattern, self.selected);
        self.focus.map(move |f| &mut self.project.patterns[p].steps[t][f])
    }

    pub fn clear_track(&mut self) {
        let p = self.project.active_pattern;
        self.project.patterns[p].steps[self.selected] = [Step::default(); STEPS];
        let name = TrackKind::ALL[self.selected].name();
        self.notify(format!("Cleared {name} in pattern {}", pattern_name(p)));
    }

    pub fn copy_pattern(&mut self) {
        let from = self.project.active_pattern;
        let to = 1 - from;
        self.project.patterns[to] = self.project.patterns[from];
        self.notify(format!("Copied pattern {} to {}", pattern_name(from), pattern_name(to)));
    }

    pub fn open_manual(&mut self, page: crate::manual::Page) {
        self.manual = Some(crate::manual::Manual::new(page));
    }

    /// Give the other pattern the same sound for the selected track.
    pub fn copy_sound_to_other_pattern(&mut self) {
        let to = 1 - self.project.active_pattern;
        let sound = *self.sound();
        self.project.patterns[to].sounds[self.selected] = sound;
        let name = TrackKind::ALL[self.selected].name();
        self.notify(format!("Copied the {name} sound to pattern {}", pattern_name(to)));
    }

    pub fn tap_tempo(&mut self) {
        let now = Instant::now();
        self.taps.retain(|t| now.duration_since(*t) < Duration::from_secs(2));
        self.taps.push(now);
        if self.taps.len() >= 3 {
            let span = now.duration_since(self.taps[0]).as_secs_f32();
            let bpm = 60.0 * (self.taps.len() - 1) as f32 / span;
            if (60.0..=200.0).contains(&bpm) {
                self.project.bpm = (bpm * 10.0).round() / 10.0;
            }
        }
    }

    // ---- sound design -------------------------------------------------------

    /// Switch the selected track to another engine (starting from its first preset).
    /// Number of knobs the right jog can reach on the selected track.
    pub fn sound_knob_count(&self) -> usize {
        self.sound().engine.params().len() + TRACK_KNOBS
    }

    /// Right jog turned (outer ring): move the knob highlight.
    fn turn_knob_select(&mut self, delta: i32) {
        self.select_ticks += delta;
        let moves = self.select_ticks / KNOB_SELECT_TICKS;
        if moves == 0 {
            return;
        }
        self.select_ticks -= moves * KNOB_SELECT_TICKS;
        let n = self.sound_knob_count() as i32;
        let current = (self.knob_focus as i32).min(n - 1);
        self.knob_focus = (current + moves).rem_euclid(n) as usize;
        self.knob_focus_moved = true;
        self.choice_ticks = 0;
    }

    /// Right jog turned while touching the top plate: change the highlighted knob.
    fn adjust_focused_knob(&mut self, delta: i32) {
        let engine = self.sound().engine;
        let specs = engine.params();
        let i = self.knob_focus.min(self.sound_knob_count() - 1);
        let step = delta as f32 * KNOB_STEP;
        if i < specs.len() {
            let v = self.sound().params[i];
            let new = match specs[i].choices() {
                Some(opts) => {
                    self.choice_ticks += delta;
                    let moves = self.choice_ticks / CHOICE_TICKS;
                    if moves == 0 {
                        return;
                    }
                    self.choice_ticks -= moves * CHOICE_TICKS;
                    let last = opts.len() as i32 - 1;
                    let idx = (engine::sound::choice_index(v, opts.len()) as i32 + moves).clamp(0, last);
                    idx as f32 / last.max(1) as f32
                }
                None => (v + step).clamp(0.0, 1.0),
            };
            self.sound_mut().params[i] = new;
        } else {
            let s = self.sound_mut();
            match i - specs.len() {
                0 => s.level = (s.level + step).clamp(0.0, 1.0),
                1 => s.pan = (s.pan + step * 2.0).clamp(-1.0, 1.0),
                2 => s.drive = (s.drive + step).clamp(0.0, 1.0),
                3 => s.filter = (s.filter + step * 2.0).clamp(-1.0, 1.0),
                4 => s.delay = (s.delay + step).clamp(0.0, 1.0),
                _ => s.reverb = (s.reverb + step).clamp(0.0, 1.0),
            }
        }
    }

    /// Name and value of the knob the right jog points at (for the on-screen hint).
    pub fn focused_knob_text(&self) -> (String, String) {
        let s = self.sound();
        let specs = s.engine.params();
        let i = self.knob_focus.min(self.sound_knob_count() - 1);
        if i < specs.len() {
            (specs[i].name.to_string(), specs[i].display(s.params[i]))
        } else {
            let j = i - specs.len();
            let value = match j {
                0 => format!("{:.0}%", s.level * 100.0),
                1 => format!("{:+.0}", s.pan * 100.0),
                2 => format!("{:.0}%", s.drive * 100.0),
                3 => format!("{:+.0}%", s.filter * 100.0),
                4 => format!("{:.0}%", s.delay * 100.0),
                _ => format!("{:.0}%", s.reverb * 100.0),
            };
            (TRACK_KNOB_NAMES[j].to_string(), value)
        }
    }

    pub fn set_engine(&mut self, engine: SoundEngine) {
        let s = self.sound_mut();
        if s.engine == engine {
            return;
        }
        s.engine = engine;
        s.params = presets_for(engine).next().map(|p| p.params()).unwrap_or_else(|| engine.defaults());
        self.audition();
    }

    pub fn load_params(&mut self, params: [f32; MAX_PARAMS]) {
        self.sound_mut().params = params;
        self.audition();
    }

    /// Back to the engine's default settings.
    pub fn init_sound(&mut self) {
        let engine = self.sound().engine;
        self.load_params(engine.defaults());
    }

    /// New random settings around the engine defaults (choices fully random).
    pub fn randomize_sound(&mut self) {
        let engine = self.sound().engine;
        let mut params = self.sound().params;
        for (i, spec) in engine.params().iter().enumerate() {
            let r = self.next_random();
            params[i] = if spec.choices().is_some() { r } else { spec.default + (r - spec.default) * 0.75 };
        }
        self.load_params(params);
        self.notify("Randomized. Keep it, or press Randomize again");
    }

    /// Play the selected sound once when stopped so edits can be heard.
    fn audition(&mut self) {
        if !self.playing() {
            self.preview_selected();
        }
    }

    pub fn save_user_preset(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let s = *self.sound();
        presets::upsert(&mut self.user_presets, UserPreset::new(name, s.engine, &s.params));
        match presets::save(&self.user_presets) {
            Ok(()) => self.notify(format!("Saved preset \"{name}\"")),
            Err(e) => self.notify(format!("Could not save the preset: {e:#}")),
        }
    }

    fn next_random(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f32 / u32::MAX as f32
    }

    /// Live mode: left pads 1-8 play the eight tracks; right pads play notes on
    /// the selected pitched track (or the bass). While playing, each hit is
    /// also written to the nearest step.
    fn live_pad(&mut self, deck: usize, pad: usize) {
        let (track, note) = if deck == 0 {
            let track = pad.min(TRACKS - 1);
            let note = if self.project.sound(track).engine.is_pitched() {
                self.focused_step().map(|s| s.note).unwrap_or(if track == 7 { 33 } else { 36 })
            } else {
                36
            };
            (track, note)
        } else {
            let track = if self.sound().engine.is_pitched() { self.selected } else { BASS };
            (track, LIVE_NOTES[pad.min(7)])
        };
        self.preview(track, 115, note);
        if let Some(audio) = &self.audio
            && audio.status.playing()
        {
            let step = audio.status.phase().round() as usize % STEPS;
            let p = self.project.active_pattern;
            self.project.patterns[p].steps[track][step] = Step { on: true, velocity: 115, note };
        }
        self.selected = track;
    }

    /// Right jog: change the focused step's note (pitched sounds) or velocity.
    fn nudge_focus(&mut self, delta: i32) {
        if self.sound().engine.is_pitched() {
            self.jog[1] += delta;
            let semis = self.jog[1] / NOTE_TICKS;
            if semis == 0 {
                return;
            }
            self.jog[1] -= semis * NOTE_TICKS;
            let playing = self.playing();
            let sel = self.selected;
            if let Some(s) = self.focused_step_mut() {
                s.note = (i32::from(s.note) + semis).clamp(24, 84) as u8;
                let note = s.note;
                if !playing {
                    self.preview(sel, 110, note);
                }
            }
        } else if let Some(s) = self.focused_step_mut() {
            s.velocity = (i32::from(s.velocity) + delta * 2).clamp(1, 127) as u8;
        }
    }

    // ---- controller ---------------------------------------------------------

    fn handle_midi(&mut self) {
        for bytes in self.link.messages() {
            self.handle_message(&bytes);
        }
    }

    /// One raw MIDI message from the controller.
    fn handle_message(&mut self, bytes: &[u8]) {
        let msg = MidiMessage::parse(bytes);
        if let Some(w) = &mut self.wizard {
            w.feed(bytes);
            self.log_midi(format!("{msg}"));
            return;
        }
        if let Some(l) = &mut self.learning {
            if msg.signature().is_some() {
                l.released |= msg.is_note_release() || matches!(msg, MidiMessage::ControlChange { value: 0, .. });
                l.msgs.push(msg);
                l.last = Some(Instant::now());
            }
            self.log_midi(format!("{msg:<34} -> (learning)"));
            return;
        }
        let mapped = self.mapper.handle(&msg).map(|(id, ev)| (id.to_string(), ev));
        match mapped {
            Some((id, ev)) => {
                self.log_midi(format!("{msg:<34} -> {id} {ev:?}"));
                self.on_control(&id, ev);
            }
            None => self.log_midi(format!("{msg:<34} -> (not mapped)")),
        }
    }

    fn log_midi(&mut self, line: String) {
        self.monitor.push_back(line);
        while self.monitor.len() > 200 {
            self.monitor.pop_front();
        }
    }

    /// What every DDJ-200 control does (see `ui::CONTROL_HELP`).
    fn on_control(&mut self, id: &str, ev: Event) {
        if let Some(target) = id.strip_prefix("learn:") {
            let target = target.to_string();
            self.apply_learned(&target, ev);
            return;
        }
        if let Some((deck, pad)) = pad_of(id) {
            if ev == Event::Press {
                if self.live {
                    self.live_pad(deck, pad);
                } else if self.shift && deck == 0 {
                    self.select_track(pad);
                } else {
                    self.toggle_step(self.selected, deck * 8 + pad);
                }
            }
            return;
        }
        let sel = self.selected;
        // An endless encoder on a knob role (other controllers): turn its steps into a position.
        let ev = match (ev, self.knob_now(id)) {
            (Event::Delta(d), Some(now)) => Event::Value((now + d as f32 * KNOB_STEP * 2.0).clamp(0.0, 1.0)),
            _ => ev,
        };
        match (id, ev) {
            ("deck1.play", Event::Press) => self.toggle_play(),
            ("deck1.cue", Event::Press) => self.stop(),
            ("deck1.sync", Event::Press) => self.tap_tempo(),
            ("deck1.shift" | "deck2.shift", Event::Press) => self.shift = true,
            ("deck1.shift" | "deck2.shift", Event::Release) => self.shift = false,
            ("deck2.play", Event::Press) => {
                let m = &mut self.project.mutes[sel];
                *m = !*m;
            }
            ("deck2.cue", Event::Press) => {
                self.live = !self.live;
                self.notify(if self.live { "Live pads on" } else { "Step mode" });
            }
            ("deck2.sync", Event::Press) => self.clear_track(),
            ("ch1.headphone_cue", Event::Press) => self.select_track((sel + TRACKS - 1) % TRACKS),
            ("ch2.headphone_cue", Event::Press) => self.select_track((sel + 1) % TRACKS),
            ("mixer.master", Event::Press) => self.project.active_pattern = 1 - self.project.active_pattern,
            ("mixer.transition_fx", Event::Press) => self.copy_pattern(),
            ("deck1.jog_top" | "deck1.jog_ring", Event::Delta(d)) => {
                self.jog[0] += d;
                while self.jog[0] >= JOG_TICKS {
                    self.jog[0] -= JOG_TICKS;
                    self.select_track((self.selected + 1) % TRACKS);
                }
                while self.jog[0] <= -JOG_TICKS {
                    self.jog[0] += JOG_TICKS;
                    self.select_track((self.selected + TRACKS - 1) % TRACKS);
                }
            }
            // Right jog: turn = choose a sound knob, touch the top + turn = change
            // it, SHIFT + turn = note / velocity of the selected step.
            ("deck2.jog_touch", Event::Press)
            | ("deck2.jog_touch" | "deck2.jog_top" | "deck2.jog_ring", Event::Touch(true)) => {
                self.jog2_touched = true;
                self.jog2_touch_seen = true;
                self.choice_ticks = 0;
            }
            ("deck2.jog_touch", Event::Release)
            | ("deck2.jog_touch" | "deck2.jog_top" | "deck2.jog_ring", Event::Touch(false)) => {
                self.jog2_touched = false;
                self.jog2_touch_seen = true;
            }
            ("deck2.jog_top" | "deck2.jog_ring", Event::Delta(d)) => {
                if self.shift {
                    self.nudge_focus(d);
                } else {
                    // Prefer the touch sensor; without one, the top-plate control means "change".
                    let change = if self.jog2_touch_seen { self.jog2_touched } else { id == "deck2.jog_top" };
                    if change {
                        self.adjust_focused_knob(d);
                    } else {
                        self.turn_knob_select(d);
                    }
                }
            }
            ("deck1.tempo", Event::Value(v)) => self.project.bpm = ((110.0 + v * 40.0) * 10.0).round() / 10.0,
            ("deck2.tempo", Event::Value(v)) => self.project.swing = 0.5 + v * 0.25,
            ("ch1.hi" | "ch1.mid" | "ch1.low", Event::Value(v)) => {
                let slot = match id {
                    "ch1.hi" => 0,
                    "ch1.mid" => 1,
                    _ => 2,
                };
                let s = self.project.sound_mut(sel);
                s.params[s.engine.macros()[slot]] = v;
            }
            ("ch1.cfx", Event::Value(v)) => self.project.sound_mut(sel).filter = bipolar(v),
            ("ch2.cfx", Event::Value(v)) => self.project.master.filter = bipolar(v),
            ("ch2.hi", Event::Value(v)) => self.project.master.delay_level = v,
            ("ch2.mid", Event::Value(v)) => self.project.master.reverb_level = v,
            ("ch2.low", Event::Value(v)) => self.project.master.drive = v,
            ("ch1.fader", Event::Value(v)) => self.project.master.drums = v,
            ("ch2.fader", Event::Value(v)) => self.project.master.synths = v,
            ("mixer.crossfader", Event::Value(v)) => {
                let side = if v < 0.4 { Some(0) } else if v > 0.6 { Some(1) } else { None };
                if let Some(s) = side
                    && self.xfader_side != Some(s)
                {
                    self.xfader_side = Some(s);
                    self.project.active_pattern = s;
                }
            }
            _ => {}
        }
    }

    /// Where a knob / fader role stands now (0..1), for controls that send steps.
    fn knob_now(&self, id: &str) -> Option<f32> {
        let s = self.project.sound(self.selected);
        let m = &self.project.master;
        Some(match id {
            "deck1.tempo" => (self.project.bpm - 110.0) / 40.0,
            "deck2.tempo" => (self.project.swing - 0.5) / 0.25,
            "ch1.hi" => s.params[s.engine.macros()[0]],
            "ch1.mid" => s.params[s.engine.macros()[1]],
            "ch1.low" => s.params[s.engine.macros()[2]],
            "ch1.cfx" => (s.filter + 1.0) / 2.0,
            "ch2.cfx" => (m.filter + 1.0) / 2.0,
            "ch2.hi" => m.delay_level,
            "ch2.mid" => m.reverb_level,
            "ch2.low" => m.drive,
            "ch1.fader" => m.drums,
            "ch2.fader" => m.synths,
            _ => return None,
        })
    }

    /// Pads show the selected track's steps (the playhead blinks); in live
    /// mode every pad is lit. PLAY / CUE / right PLAY show state.
    fn update_leds(&mut self) {
        let connected = self.link.connected();
        if connected != self.was_connected {
            self.was_connected = connected;
            self.leds.clear(); // resend everything after (re)connecting
        }
        let (Some(profile), true) = (&self.profile, connected) else { return };
        if self.wizard.is_some() || !profile.device.lights_on() {
            return;
        }
        let playing = self.playing();
        let playhead = self.audio.as_ref().filter(|_| playing).map(|a| a.status.step());
        let steps = &self.project.patterns[self.project.active_pattern].steps[self.selected];
        let mut want: Vec<(String, bool)> = Vec::with_capacity(19);
        for deck in 0..2 {
            for pad in 0..8 {
                let step = deck * 8 + pad;
                let lit = self.live || (steps[step].on != (playhead == Some(step)));
                want.push((format!("deck{}.pad{}", deck + 1, pad + 1), lit));
            }
        }
        want.push(("deck1.play".into(), playing));
        want.push(("deck2.cue".into(), self.live));
        want.push(("deck2.play".into(), self.project.mutes[self.selected]));
        let mut out = Vec::new();
        for (id, on) in want {
            if self.leds.get(&id) != Some(&on) {
                if let Some(msg) = led_message(profile, &id, on) {
                    out.push(msg);
                }
                self.leds.insert(id, on);
            }
        }
        for msg in out {
            self.link.send(&msg);
        }
    }

    pub fn start_wizard(&mut self) {
        let port = self.link.name().or(self.profile_device.as_deref()).unwrap_or("Controller").to_string();
        self.wizard = Some(Wizard::new(&port));
        self.live = false;
        self.learning = None;
    }

    pub fn cancel_wizard(&mut self) {
        self.wizard = None;
        self.leds.clear();
    }

    pub fn finish_wizard(&mut self) {
        let Some(w) = self.wizard.take() else { return };
        let device = w.profile.device.input_port.clone();
        let mut profile = w.profile;
        profile.device.output_port = self.link.name().map(str::to_string);
        // Keep the controls linked with "Learn" and the lights choice.
        if let Some(old) = &self.profile {
            profile.device.lights = old.device.lights;
            for c in old.controls.iter().filter(|c| c.id.starts_with("learn:")) {
                profile.upsert(c.clone());
            }
        }
        let count = Mapper::new(&profile).len();
        self.store_profile(&device, profile);
        self.notify(format!("{device} set up: {count} controls mapped"));
    }

    /// Save a controller setup and start using it.
    fn store_profile(&mut self, device: &str, profile: Profile) {
        if self.persist_profiles && let Err(e) = profile.save(&files::device_profile_path(device)) {
            self.notify(format!("Could not save the controller setup: {e:#}"));
        }
        self.mapper = Mapper::new(&profile);
        self.profile = Some(profile);
        self.profile_device = Some(device.to_string());
        self.leds.clear();
    }

    /// Load the setup of the connected controller when it changes.
    fn sync_profile(&mut self) {
        let Some(name) = self.link.name().map(str::to_string) else { return };
        if self.profile_device.as_deref() == Some(name.as_str()) {
            return;
        }
        self.profile = load_device_profile(&name);
        self.mapper = self.profile.as_ref().map(Mapper::new).unwrap_or_default();
        self.profile_device = Some(name);
        self.leds.clear();
        self.learning = None;
    }

    /// Pick the MIDI device to use (None = automatic: first Pioneer DDJ). Remembered.
    pub fn choose_device(&mut self, port: Option<String>) {
        self.link.set_preferred(port.clone());
        files::Settings { midi_device: port }.save();
        self.profile = None;
        self.profile_device = None;
        self.mapper = Mapper::default();
        self.learning = None;
    }

    /// Turn the controller's lights on or off (saved with its setup).
    pub fn set_lights(&mut self, on: bool) {
        let (Some(mut profile), Some(device)) = (self.profile.clone(), self.profile_device.clone()) else { return };
        if !on {
            let off: Vec<[u8; 3]> =
                self.leds.iter().filter(|(_, lit)| **lit).filter_map(|(id, _)| led_message(&profile, id, false)).collect();
            for m in off {
                self.link.send(&m);
            }
        }
        profile.device.lights = Some(on);
        self.store_profile(&device, profile);
    }

    // ---- MIDI learn ---------------------------------------------------------

    /// Wait for the next control moved on the controller and link it to `target`.
    pub fn start_learn(&mut self, target: &str, label: &str, button: bool) {
        if !self.link.connected() {
            self.notify("Connect a controller first (status bar)");
            return;
        }
        self.learning = Some(Learn {
            target: target.to_string(),
            label: label.to_string(),
            button,
            msgs: Vec::new(),
            last: None,
            released: false,
        });
    }

    pub fn cancel_learn(&mut self) {
        self.learning = None;
    }

    pub fn is_learned(&self, target: &str) -> bool {
        let id = format!("learn:{target}");
        self.profile.as_ref().is_some_and(|p| p.controls.iter().any(|c| c.id == id))
    }

    pub fn forget_learn(&mut self, target: &str) {
        let (Some(mut profile), Some(device)) = (self.profile.clone(), self.profile_device.clone()) else { return };
        let id = format!("learn:{target}");
        profile.controls.retain(|c| c.id != id);
        self.store_profile(&device, profile);
        self.notify("Controller link removed");
    }

    /// Finish learning once the control has been still for a moment.
    fn tick_learn(&mut self, now: Instant) {
        let Some(l) = &self.learning else { return };
        let Some(last) = l.last else { return };
        let quiet = if l.button && l.released { 250 } else { 700 };
        if now.saturating_duration_since(last) >= Duration::from_millis(quiet) {
            self.finish_learn();
        }
    }

    fn finish_learn(&mut self) {
        let Some(l) = self.learning.take() else { return };
        let expected = if l.button { Kind::Button } else { Kind::Absolute };
        let c = classify(&l.msgs, expected);
        if matches!(c.kind, Kind::Unknown | Kind::Skipped) || c.inputs.is_empty() {
            self.notify(format!("Nothing to link for {}. Try again.", l.label));
            return;
        }
        let device = self.link.name().or(self.profile_device.as_deref()).unwrap_or("Controller").to_string();
        let mut profile = self.profile.clone().unwrap_or_else(|| {
            let mut p = Profile::new(&device);
            p.device.input_port = device.clone();
            p
        });
        // The new link takes over its messages from any other control.
        let sigs: Vec<_> = c.inputs.iter().filter_map(|i| i.signature()).collect();
        for other in &mut profile.controls {
            other.inputs.retain(|i| i.signature().is_none_or(|s| !sigs.contains(&s)));
        }
        profile.upsert(Control {
            id: format!("learn:{}", l.target),
            label: l.label.clone(),
            expected,
            kind: c.kind,
            inputs: c.inputs,
            led: Some(false),
            encoding: c.encoding.map(|e| e.as_str().to_string()),
            notes: c.notes,
        });
        self.store_profile(&device, profile);
        self.notify(format!("Linked {} to your controller", l.label));
    }

    /// A control linked with "Learn" moved.
    fn apply_learned(&mut self, target: &str, ev: Event) {
        let step = |v: &mut f32, ev: Event, bipolar: bool| {
            let (lo, hi) = if bipolar { (-1.0, 1.0) } else { (0.0, 1.0) };
            match ev {
                Event::Value(x) => *v = if bipolar { self::bipolar(x) } else { x },
                Event::Delta(d) => *v = (*v + d as f32 * KNOB_STEP * (hi - lo)).clamp(lo, hi),
                _ => {}
            }
        };
        if let Some(t) = target.strip_prefix("track.").and_then(|t| t.parse::<usize>().ok()) {
            if ev == Event::Press {
                self.select_track(t);
            }
            return;
        }
        for (prefix, solo) in [("mute.", false), ("solo.", true)] {
            if let Some(t) = target.strip_prefix(prefix).and_then(|t| t.parse::<usize>().ok()) {
                if ev == Event::Press && t < TRACKS {
                    let flag = if solo { &mut self.project.solos[t] } else { &mut self.project.mutes[t] };
                    *flag = !*flag;
                }
                return;
            }
        }
        match target {
            "transport.play" if ev == Event::Press => self.toggle_play(),
            "pattern.a" if ev == Event::Press => self.project.active_pattern = 0,
            "pattern.b" if ev == Event::Press => self.project.active_pattern = 1,
            "live" if ev == Event::Press => self.live = !self.live,
            "swing" => {
                let mut v = (self.project.swing - 0.5) / 0.25;
                step(&mut v, ev, false);
                self.project.swing = 0.5 + v * 0.25;
            }
            "tempo" => {
                let mut v = (self.project.bpm - 60.0) / 140.0;
                step(&mut v, ev, false);
                self.project.bpm = ((60.0 + v * 140.0) * 10.0).round() / 10.0;
            }
            _ => {
                if let Some((value, bipolar)) = self.learn_value(target) {
                    step(value, ev, bipolar);
                }
            }
        }
    }

    /// The knob value behind a learn target, and whether it is bipolar.
    fn learn_value(&mut self, target: &str) -> Option<(&mut f32, bool)> {
        // "t3.p5" = knob 5 of track 3's sound; "t3.level" = its Track knobs.
        let track = target
            .strip_prefix('t')
            .and_then(|rest| rest.split_once('.'))
            .and_then(|(t, field)| Some((t.parse::<usize>().ok().filter(|t| *t < TRACKS)?, field)));
        if let Some((t, field)) = track {
            let s = self.project.sound_mut(t);
            if let Some(i) = field.strip_prefix('p').and_then(|i| i.parse::<usize>().ok()) {
                return (i < s.engine.params().len()).then(move || (&mut s.params[i], false));
            }
            return match field {
                "level" => Some((&mut s.level, false)),
                "pan" => Some((&mut s.pan, true)),
                "drive" => Some((&mut s.drive, false)),
                "filter" => Some((&mut s.filter, true)),
                "delay" => Some((&mut s.delay, false)),
                "reverb" => Some((&mut s.reverb, false)),
                _ => None,
            };
        }
        let m = &mut self.project.master;
        match target.strip_prefix("master.")? {
            "volume" => Some((&mut m.volume, false)),
            "drive" => Some((&mut m.drive, false)),
            "filter" => Some((&mut m.filter, true)),
            "drums" => Some((&mut m.drums, false)),
            "synths" => Some((&mut m.synths, false)),
            "delay_time" => Some((&mut m.delay_time, false)),
            "delay_feedback" => Some((&mut m.delay_feedback, false)),
            "delay_tone" => Some((&mut m.delay_tone, false)),
            "delay_level" => Some((&mut m.delay_level, false)),
            "reverb_size" => Some((&mut m.reverb_size, false)),
            "reverb_damp" => Some((&mut m.reverb_damp, false)),
            "reverb_level" => Some((&mut m.reverb_level, false)),
            _ => None,
        }
    }

    // ---- audio --------------------------------------------------------------

    pub fn restart_audio(&mut self) {
        self.audio = None; // close the old stream first
        match AudioOut::start(self.project) {
            Ok(a) => {
                self.audio = Some(a);
                self.sent = Some(self.project);
                self.audio_error = None;
            }
            Err(e) => self.audio_error = Some(format!("{e:#}")),
        }
    }

    fn sync_engine(&mut self) {
        if self.sent != Some(self.project) {
            let project = self.project;
            if let Some(a) = &mut self.audio
                && a.send(Command::SetProject(project))
            {
                self.sent = Some(project);
            }
        }
    }

    /// Read trigger counters, meters and the scope from the engine.
    fn update_motion(&mut self, now: f64) {
        let m = &mut self.motion;
        let dt = (now - m.last).clamp(0.0, 0.1) as f32;
        m.last = now;
        let fall = dt * 1.8;
        match &self.audio {
            Some(a) => {
                for t in 0..TRACKS {
                    let n = a.status.triggers(t);
                    if n != m.seen[t] {
                        m.seen[t] = n;
                        m.flash[t] = now;
                    }
                    m.meters[t] = a.status.track_peak(t).max(m.meters[t] - fall);
                }
                for c in 0..2 {
                    m.out[c] = a.status.peak(c).max(m.out[c] - fall);
                }
                a.status.scope(&mut m.scope);
            }
            None => {
                m.meters.iter_mut().for_each(|v| *v = (*v - fall).max(0.0));
                m.out.iter_mut().for_each(|v| *v = (*v - fall).max(0.0));
            }
        }
    }

    // ---- files --------------------------------------------------------------

    pub fn dirty(&self) -> bool {
        self.project != self.saved
    }

    fn confirm_discard(&self) -> bool {
        !self.dirty()
            || rfd::MessageDialog::new()
                .set_title("Techno Groovebox")
                .set_description("You have unsaved changes. Discard them?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .set_level(rfd::MessageLevel::Warning)
                .show()
                == rfd::MessageDialogResult::Yes
    }

    pub fn new_project(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        self.stop();
        self.project = Project::empty();
        self.saved = self.project;
        self.file = None;
        self.focus = None;
        self.notify("New project");
    }

    pub fn open_project(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open project")
            .add_filter("Techno Groovebox project", &[files::EXTENSION])
            .set_directory(files::songs_dir())
            .pick_file()
        else {
            return;
        };
        match files::load_project(&path) {
            Ok(p) => {
                self.stop();
                self.project = p;
                self.saved = p;
                self.focus = None;
                self.notify(format!("Opened {}", file_label(&path)));
                self.file = Some(path);
            }
            Err(e) => self.notify(format!("Could not open: {e:#}")),
        }
    }

    pub fn save(&mut self, save_as: bool) {
        let path = if save_as { None } else { self.file.clone() };
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .set_title("Save project")
                .add_filter("Techno Groovebox project", &[files::EXTENSION])
                .set_directory(files::songs_dir())
                .set_file_name("my-track.techno")
                .save_file()
                .map(|p| files::with_extension(p, files::EXTENSION))
        });
        let Some(path) = path else { return };
        match files::save_project(&path, &self.project) {
            Ok(()) => {
                self.saved = self.project;
                self.notify(format!("Saved {}", file_label(&path)));
                self.file = Some(path);
            }
            Err(e) => self.notify(format!("Could not save: {e:#}")),
        }
    }

    pub fn export_wav(&mut self) {
        let stem = self
            .file
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "loop".into());
        let pattern = pattern_name(self.project.active_pattern);
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export WAV")
            .add_filter("WAV audio", &["wav"])
            .set_directory(files::songs_dir())
            .set_file_name(format!("{stem}-{pattern}.wav"))
            .save_file()
        else {
            return;
        };
        let path = files::with_extension(path, "wav");
        match files::export_wav(&path, &self.project, 4) {
            Ok(()) => self.notify(format!("Exported 4 bars of pattern {pattern} to {}", file_label(&path))),
            Err(e) => self.notify(format!("Export failed: {e:#}")),
        }
    }

    fn autosave(&mut self, force: bool) {
        if self.snapshot.is_some() {
            return; // screenshot runs must not touch the user's autosave
        }
        let due = force || self.last_autosave.elapsed() > Duration::from_secs(20);
        if due && self.project != self.autosaved {
            if files::save_project(&files::autosave_path(), &self.project).is_ok() {
                self.autosaved = self.project;
            }
            self.last_autosave = Instant::now();
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let name = self.file.as_deref().map(file_label).unwrap_or_else(|| "Untitled".into());
        let title = format!("Techno Groovebox - {name}{}", if self.dirty() { " *" } else { "" });
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

impl eframe::App for GrooveApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        // Screenshot runs leave the controller alone (it may be in use by the real app).
        if self.snapshot.is_none() {
            self.link.poll();
            self.sync_profile();
        }
        self.handle_midi();
        self.tick_learn(Instant::now());
        if self.learning.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(w) = &mut self.wizard {
            w.tick();
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            if self.manual.is_some() {
                self.manual = None;
            } else {
                self.open_manual(crate::manual::Page::Start);
            }
        }
        if self.manual.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.manual = None;
        }
        self.update_motion(now);

        crate::ui::draw(self, ui);

        self.sync_engine();
        self.update_leds();
        self.autosave(false);
        self.update_title(&ctx);
        if let Some(s) = &mut self.snapshot {
            s.tick(&ctx);
        }
        let recent_hit = self.motion.flash.iter().any(|t| now - t < 1.5);
        let sounding = self.motion.out.iter().any(|v| *v > 0.001);
        if self.playing() || recent_hit || sounding || self.wizard.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosave(true);
        // Leave the controller dark.
        if let Some(profile) = &self.profile {
            let msgs: Vec<[u8; 3]> =
                self.leds.iter().filter(|(_, on)| **on).filter_map(|(id, _)| led_message(profile, id, false)).collect();
            for m in msgs {
                self.link.send(&m);
            }
        }
    }
}

/// "deck2.pad3" -> (1, 2)
fn pad_of(id: &str) -> Option<(usize, usize)> {
    let rest = id.strip_prefix("deck")?;
    let (deck, pad) = rest.split_once(".pad")?;
    let deck: usize = deck.parse().ok()?;
    let pad: usize = pad.parse().ok()?;
    ((1..=2).contains(&deck) && (1..=8).contains(&pad)).then(|| (deck - 1, pad - 1))
}

/// Knob 0..1 to -1..1 with a small dead zone at the centre detent.
fn bipolar(v: f32) -> f32 {
    let b = v * 2.0 - 1.0;
    if b.abs() < 0.04 { 0.0 } else { b }
}

pub fn pattern_name(i: usize) -> &'static str {
    if i == 0 { "A" } else { "B" }
}

pub fn file_label(path: &std::path::Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_ids() {
        assert_eq!(pad_of("deck1.pad1"), Some((0, 0)));
        assert_eq!(pad_of("deck2.pad8"), Some((1, 7)));
        assert_eq!(pad_of("deck3.pad1"), None);
        assert_eq!(pad_of("deck1.pad9"), None);
        assert_eq!(pad_of("deck1.play"), None);
    }

    #[test]
    fn knob_centre_is_off() {
        assert_eq!(bipolar(0.5), 0.0);
        assert_eq!(bipolar(0.51), 0.0);
        assert_eq!(bipolar(1.0), 1.0);
        assert_eq!(bipolar(0.0), -1.0);
    }

    fn test_app() -> GrooveApp {
        GrooveApp::build(&egui::Context::default(), Project::starter(), None, Vec::new())
    }

    /// Start learning without a connected controller (tests only).
    fn learn(app: &mut GrooveApp, target: &str, button: bool) {
        app.learning = Some(Learn {
            target: target.into(),
            label: target.into(),
            button,
            msgs: Vec::new(),
            last: None,
            released: false,
        });
    }

    fn finish(app: &mut GrooveApp) {
        app.tick_learn(Instant::now() + Duration::from_secs(2));
        assert!(app.learning.is_none(), "learning finished");
    }

    #[test]
    fn learned_knob_controls_that_knob() {
        let mut app = test_app();
        let cutoff = engine::sound::synth::CUTOFF;
        let target = format!("t{BASS}.p{cutoff}");
        let before = app.project.sound(BASS).params[cutoff];
        learn(&mut app, &target, false);
        for v in [10u8, 40, 80, 120] {
            app.handle_message(&[0xB0, 21, v]);
        }
        assert_eq!(app.project.sound(BASS).params[cutoff], before, "nothing moved while learning");
        finish(&mut app);
        assert!(app.is_learned(&target));
        app.handle_message(&[0xB0, 21, 127]);
        assert_eq!(app.project.sound(BASS).params[cutoff], 1.0);
        app.handle_message(&[0xB0, 21, 0]);
        assert_eq!(app.project.sound(BASS).params[cutoff], 0.0);

        app.forget_learn(&target);
        assert!(!app.is_learned(&target));
        app.handle_message(&[0xB0, 21, 127]);
        assert_eq!(app.project.sound(BASS).params[cutoff], 0.0, "link removed");
    }

    #[test]
    fn learned_button_takes_over_its_message() {
        let mut app = test_app();
        // A setup where the pad already starts / stops playback.
        learn(&mut app, "transport.play", true);
        app.handle_message(&[0x90, 36, 100]);
        app.handle_message(&[0x80, 36, 0]);
        finish(&mut app);
        learn(&mut app, "mute.2", true);
        app.handle_message(&[0x90, 36, 100]);
        app.handle_message(&[0x80, 36, 0]);
        finish(&mut app);
        let p = app.profile.as_ref().unwrap();
        let play = p.controls.iter().find(|c| c.id == "learn:transport.play").unwrap();
        assert!(play.inputs.is_empty(), "the newer link owns the pad");
        assert!(!app.project.mutes[2]);
        app.handle_message(&[0x90, 36, 100]);
        assert!(app.project.mutes[2]);
    }

    #[test]
    fn nothing_moved_means_nothing_linked() {
        let mut app = test_app();
        learn(&mut app, "swing", false);
        app.handle_message(&[0xF8]); // clock only
        app.tick_learn(Instant::now() + Duration::from_secs(2));
        assert!(app.learning.is_some(), "still waiting: no control moved yet");
        app.cancel_learn();
        assert!(app.profile.is_none());
    }

    #[test]
    fn encoders_turn_knob_roles() {
        let mut app = test_app();
        app.select_track(BASS);
        let slot = app.sound().engine.macros()[0];
        let before = app.sound().params[slot];
        app.on_control("ch1.hi", Event::Delta(10));
        let after = app.sound().params[slot];
        assert!((after - (before + 10.0 * KNOB_STEP * 2.0).min(1.0)).abs() < 1e-6, "{before} -> {after}");
        let bpm = app.project.bpm;
        app.on_control("deck1.tempo", Event::Delta(-5));
        assert!(app.project.bpm < bpm);
    }

    #[test]
    fn right_jog_ring_moves_the_knob_highlight() {
        let mut app = test_app();
        app.select_track(BASS); // synth engine: 22 knobs + 6 track knobs
        assert_eq!(app.sound_knob_count(), 22 + TRACK_KNOBS);
        app.on_control("deck2.jog_ring", Event::Delta(KNOB_SELECT_TICKS * 2));
        assert_eq!(app.knob_focus, 2);
        assert!(app.knob_focus_moved);
        app.on_control("deck2.jog_ring", Event::Delta(-KNOB_SELECT_TICKS * 3));
        assert_eq!(app.knob_focus, app.sound_knob_count() - 1, "wraps around to the last knob");
        assert_eq!(app.focused_knob_text().0, "Reverb");
    }

    #[test]
    fn touching_the_top_and_turning_changes_the_knob() {
        let mut app = test_app();
        app.select_track(BASS);
        app.knob_focus = engine::sound::synth::CUTOFF;
        let before = app.sound().params[app.knob_focus];
        app.on_control("deck2.jog_touch", Event::Press);
        app.on_control("deck2.jog_ring", Event::Delta(10));
        let after = app.sound().params[app.knob_focus];
        assert!((after - before - 10.0 * KNOB_STEP).abs() < 1e-6, "{before} -> {after}");
        assert_eq!(app.knob_focus, engine::sound::synth::CUTOFF, "selection did not move");
        app.on_control("deck2.jog_touch", Event::Release);
        app.on_control("deck2.jog_ring", Event::Delta(KNOB_SELECT_TICKS));
        assert_eq!(app.knob_focus, engine::sound::synth::CUTOFF + 1);
    }

    #[test]
    fn without_a_touch_sensor_the_top_plate_changes_and_the_ring_selects() {
        let mut app = test_app();
        app.knob_focus = 0; // kick tune
        let before = app.sound().params[0];
        app.on_control("deck2.jog_top", Event::Delta(5));
        assert!(app.sound().params[0] > before);
        app.on_control("deck2.jog_ring", Event::Delta(KNOB_SELECT_TICKS));
        assert_eq!(app.knob_focus, 1);
    }

    #[test]
    fn choice_knobs_step_one_option_at_a_time() {
        let mut app = test_app();
        app.select_track(BASS);
        app.knob_focus = engine::sound::synth::WAVE;
        app.on_control("deck2.jog_top", Event::Touch(true));
        app.on_control("deck2.jog_top", Event::Delta(CHOICE_TICKS - 1));
        assert_eq!(app.focused_knob_text().1, "Saw");
        app.on_control("deck2.jog_top", Event::Delta(1));
        assert_eq!(app.focused_knob_text().1, "Square");
    }

    #[test]
    fn shift_and_right_jog_still_edits_the_step_note() {
        let mut app = test_app();
        app.select_track(BASS);
        app.focus = Some(2);
        let before = app.focused_step().unwrap().note;
        app.on_control("deck1.shift", Event::Press);
        app.on_control("deck2.jog_ring", Event::Delta(NOTE_TICKS * 2));
        assert_eq!(app.focused_step().unwrap().note, before + 2);
        assert_eq!(app.knob_focus, 0, "knob highlight untouched");
    }

    #[test]
    fn track_strip_knobs_are_reachable() {
        let mut app = test_app();
        let n = app.sound().engine.params().len();
        app.knob_focus = n + 1; // pan
        app.on_control("deck2.jog_top", Event::Delta(50));
        assert!(app.sound().pan > 0.3);
        assert_eq!(app.focused_knob_text().0, "Pan");
    }

    /// End to end with the profile captured from the real DDJ-200 and the raw
    /// bytes its right jog sends.
    #[test]
    fn real_controller_right_jog_selects_and_changes_knobs() {
        let profile: Profile =
            toml::from_str(include_str!("../../controller/testdata/ddj200-captured.toml")).unwrap();
        let mut app = GrooveApp::build(&egui::Context::default(), Project::starter(), Some(profile), Vec::new());
        app.select_track(BASS);

        // Turn the outer ring clockwise: the highlight moves.
        for _ in 0..KNOB_SELECT_TICKS * 3 {
            app.handle_message(&[0xB1, 33, 65]);
        }
        assert_eq!(app.knob_focus, 3);

        // Touch the plate and turn: the highlighted knob changes, the highlight stays.
        let before = app.sound().params[3];
        app.handle_message(&[0x91, 54, 127]);
        for _ in 0..20 {
            app.handle_message(&[0xB1, 34, 65]);
        }
        assert_eq!(app.knob_focus, 3);
        assert!(app.sound().params[3] > before, "{} -> {}", before, app.sound().params[3]);

        // Let go and turn the ring back: the highlight moves again.
        app.handle_message(&[0x91, 54, 0]);
        for _ in 0..KNOB_SELECT_TICKS {
            app.handle_message(&[0xB1, 33, 63]);
        }
        assert_eq!(app.knob_focus, 2);

        // The left jog still chooses tracks.
        let track = app.selected;
        for _ in 0..JOG_TICKS {
            app.handle_message(&[0xB0, 33, 65]);
        }
        assert_eq!(app.selected, (track + 1) % TRACKS);
    }

    #[test]
    fn editing_a_sound_on_a_leaves_b_alone_until_copied() {
        let mut app = test_app();
        app.select_track(BASS);
        app.project.active_pattern = 0;
        app.knob_focus = engine::sound::synth::CUTOFF;
        app.on_control("deck2.jog_top", Event::Delta(40));
        let a = app.project.patterns[0].sounds[BASS];
        let b = app.project.patterns[1].sounds[BASS];
        assert_ne!(a, b, "B kept its own sound");
        app.on_control("ch1.cfx", Event::Value(0.0));
        assert_eq!(app.project.patterns[1].sounds[BASS].filter, 0.0, "controller knobs also edit only A");
        app.copy_sound_to_other_pattern();
        assert_eq!(app.project.patterns[1].sounds[BASS], app.project.patterns[0].sounds[BASS]);
        app.on_control("deck2.play", Event::Press);
        assert!(app.project.mutes[BASS], "mute is shared by both patterns");
    }

    #[test]
    fn flash_fades() {
        let mut m = Motion::new();
        m.flash[2] = 10.0;
        assert_eq!(m.flash(2, 10.0, 0.25), 1.0);
        assert!(m.flash(2, 10.1, 0.25) < 1.0);
        assert_eq!(m.flash(2, 10.3, 0.25), 0.0);
        assert_eq!(m.flash(0, 10.0, 0.25), 0.0);
    }
}
