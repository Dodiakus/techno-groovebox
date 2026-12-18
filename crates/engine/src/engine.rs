//! The engine: sequencer + 8 track voices + stereo mixer with delay and
//! reverb, driven by the audio callback.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use crate::dsp::{DjFilter, PingPong, Reverb, limit};
use crate::project::{Project, STEPS, TRACKS, TrackKind};
use crate::sound::{DELAY_TIME_STEPS, choice_index};
use crate::voices::TrackVoice;

/// Messages from the app to the audio thread. All `Copy`: no allocation.
#[derive(Debug, Clone, Copy)]
pub enum Command {
    /// Replace the whole project (pattern edits, knob moves, tempo, ...).
    SetProject(Project),
    Play,
    /// Stop and rewind to step 1.
    Stop,
    /// Play a track's sound now (live pads, previews).
    Trigger { track: u8, velocity: u8, note: u8 },
}

/// Samples kept for the oscilloscope.
pub const SCOPE_LEN: usize = 2048;

/// Read-only view of the engine for the UI, updated after every block.
#[derive(Debug)]
pub struct Status {
    playing: AtomicBool,
    phase_bits: AtomicU32,
    step: AtomicU32,
    pattern: AtomicU32,
    peak: [AtomicU32; 2],
    track_peak: [AtomicU32; TRACKS],
    triggers: [AtomicU32; TRACKS],
    scope: Box<[AtomicU32]>,
    scope_pos: AtomicUsize,
}

impl Status {
    fn new() -> Self {
        Self {
            playing: AtomicBool::new(false),
            phase_bits: AtomicU32::new(0),
            step: AtomicU32::new(0),
            pattern: AtomicU32::new(0),
            peak: Default::default(),
            track_peak: Default::default(),
            triggers: Default::default(),
            scope: (0..SCOPE_LEN).map(|_| AtomicU32::new(0)).collect(),
            scope_pos: AtomicUsize::new(0),
        }
    }

    pub fn playing(&self) -> bool {
        self.playing.load(Relaxed)
    }
    /// Position in steps, 0.0..16.0.
    pub fn phase(&self) -> f32 {
        f32::from_bits(self.phase_bits.load(Relaxed))
    }
    /// The last step that was triggered (the playhead).
    pub fn step(&self) -> usize {
        self.step.load(Relaxed) as usize
    }
    /// The pattern that is actually playing (0 = A, 1 = B).
    pub fn pattern(&self) -> usize {
        self.pattern.load(Relaxed) as usize
    }
    /// Output peak of the last block per channel, 0..=1.
    pub fn peak(&self, channel: usize) -> f32 {
        f32::from_bits(self.peak[channel.min(1)].load(Relaxed))
    }
    /// A track's output peak in the last block.
    pub fn track_peak(&self, track: usize) -> f32 {
        f32::from_bits(self.track_peak[track].load(Relaxed))
    }
    /// Counts up every time the track's sound is triggered (for UI flashes).
    pub fn triggers(&self, track: usize) -> u32 {
        self.triggers[track].load(Relaxed)
    }
    /// Copy the most recent `out.len()` scope samples (oldest first).
    pub fn scope(&self, out: &mut [f32]) {
        let n = out.len().min(SCOPE_LEN);
        let end = self.scope_pos.load(Relaxed);
        let start = end + SCOPE_LEN - n;
        for (i, o) in out.iter_mut().take(n).enumerate() {
            *o = f32::from_bits(self.scope[(start + i) % SCOPE_LEN].load(Relaxed));
        }
    }
}

/// Length of one 16th-note step in samples.
pub fn step_len_samples(bpm: f32, sample_rate: f32) -> f64 {
    f64::from(sample_rate) * 60.0 / f64::from(bpm.max(1.0)) / 4.0
}

pub struct Engine {
    sr: f32,
    project: Project,
    playing: bool,
    /// Position in steps (0..16).
    phase: f64,
    next_step: usize,
    last_step: usize,
    playing_pattern: usize,
    voices: [TrackVoice; TRACKS],
    filters: [DjFilter; TRACKS],
    master_filter: [DjFilter; 2],
    delay: PingPong,
    reverb: Reverb,
    status: Arc<Status>,
    // Per-block caches.
    pans: [(f32, f32); TRACKS],
    any_solo: bool,
    delay_len: usize,
    delay_tone: f32,
    peaks: [f32; 2],
    track_peaks: [f32; TRACKS],
    trig_counts: [u32; TRACKS],
    scope_pos: usize,
    scope_skip: bool,
}

impl Engine {
    pub fn new(sample_rate: f32, project: Project) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            sr,
            project,
            playing: false,
            phase: 0.0,
            next_step: 0,
            last_step: 0,
            playing_pattern: project.active_pattern.min(1),
            voices: std::array::from_fn(|i| TrackVoice::new(0x0BAD_5EED ^ (i as u32).wrapping_mul(0x9E37_79B9))),
            filters: [DjFilter::default(); TRACKS],
            master_filter: [DjFilter::default(); 2],
            // 1/2 note at 60 BPM = 2 s, plus headroom.
            delay: PingPong::new((sr * 2.2) as usize),
            reverb: Reverb::new(sr),
            status: Arc::new(Status::new()),
            pans: [(0.707, 0.707); TRACKS],
            any_solo: false,
            delay_len: 1,
            delay_tone: 0.5,
            peaks: [0.0; 2],
            track_peaks: [0.0; TRACKS],
            trig_counts: [0; TRACKS],
            scope_pos: 0,
            scope_skip: false,
        }
    }

    pub fn status(&self) -> Arc<Status> {
        self.status.clone()
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    pub fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::SetProject(p) => {
                self.project = p;
                // While stopped, the edited pattern is the one you hear (previews).
                if !self.playing {
                    self.playing_pattern = p.active_pattern.min(1);
                }
            }
            Command::Play => {
                if !self.playing {
                    self.playing = true;
                    self.phase = 0.0;
                    self.next_step = 0;
                    self.playing_pattern = self.project.active_pattern.min(1);
                }
            }
            Command::Stop => {
                self.playing = false;
                self.phase = 0.0;
                self.next_step = 0;
                self.last_step = 0;
                self.playing_pattern = self.project.active_pattern.min(1);
            }
            Command::Trigger { track, velocity, note } => {
                self.trigger_track(usize::from(track), velocity, note);
            }
        }
    }

    /// Render interleaved stereo into `out` (len = frames * 2).
    pub fn process_block(&mut self, out: &mut [f32]) {
        self.prepare_block();
        for frame in out.chunks_exact_mut(2) {
            let (l, r) = self.next_frame();
            frame[0] = l;
            frame[1] = r;
        }
        self.publish();
    }

    fn prepare_block(&mut self) {
        let sr = self.sr;
        let sounds = &self.project.patterns[self.playing_pattern].sounds;
        for (voice, s) in self.voices.iter_mut().zip(sounds) {
            voice.update(s.engine, &s.params, sr);
        }
        for (pan, s) in self.pans.iter_mut().zip(sounds) {
            let a = (s.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            *pan = (a.cos(), a.sin());
        }
        self.any_solo = self.project.solos.iter().any(|s| *s);
        let m = &self.project.master;
        let steps = DELAY_TIME_STEPS[choice_index(m.delay_time, DELAY_TIME_STEPS.len())];
        self.delay_len = (step_len_samples(self.project.bpm, sr) * f64::from(steps)) as usize;
        let fc = 500.0 * 32f32.powf(m.delay_tone.clamp(0.0, 1.0));
        self.delay_tone = 1.0 - (-std::f32::consts::TAU * fc / sr).exp();
    }

    fn publish(&mut self) {
        let st = &self.status;
        st.playing.store(self.playing, Relaxed);
        st.phase_bits.store((self.phase as f32).to_bits(), Relaxed);
        st.step.store(self.last_step as u32, Relaxed);
        st.pattern.store(self.playing_pattern as u32, Relaxed);
        for c in 0..2 {
            st.peak[c].store(self.peaks[c].to_bits(), Relaxed);
        }
        for t in 0..TRACKS {
            st.track_peak[t].store(self.track_peaks[t].to_bits(), Relaxed);
            st.triggers[t].store(self.trig_counts[t], Relaxed);
        }
        st.scope_pos.store(self.scope_pos, Relaxed);
        self.peaks = [0.0; 2];
        self.track_peaks = [0.0; TRACKS];
    }

    fn swing_offset(&self, step: usize) -> f64 {
        if step % 2 == 1 { (f64::from(self.project.swing.clamp(0.5, 0.75)) - 0.5) * 2.0 } else { 0.0 }
    }

    #[inline]
    fn next_frame(&mut self) -> (f32, f32) {
        if self.playing {
            while self.next_step < STEPS
                && self.phase >= self.next_step as f64 + self.swing_offset(self.next_step)
            {
                self.trigger_step(self.next_step);
                self.last_step = self.next_step;
                self.next_step += 1;
            }
            self.phase += 1.0 / step_len_samples(self.project.bpm, self.sr);
            if self.phase >= STEPS as f64 {
                self.phase -= STEPS as f64;
                self.next_step = 0;
                self.playing_pattern = self.project.active_pattern.min(1);
            }
        }
        self.mix()
    }

    fn trigger_step(&mut self, step: usize) {
        let pattern = self.project.patterns[self.playing_pattern];
        for (track, steps) in pattern.steps.iter().enumerate() {
            let s = steps[step];
            if s.on && !self.project.mutes[track] {
                self.trigger_track(track, s.velocity, s.note);
            }
        }
    }

    fn trigger_track(&mut self, track: usize, velocity: u8, note: u8) {
        if track >= TRACKS {
            return;
        }
        let sound = &self.project.patterns[self.playing_pattern].sounds[track];
        let vel = f32::from(velocity.min(127)) / 127.0;
        let step_len = step_len_samples(self.project.bpm, self.sr) as f32;
        self.voices[track].trigger(sound.engine, &sound.params, vel, note, step_len, self.sr);
        if TrackKind::ALL[track] == TrackKind::ClosedHat {
            let open = TrackKind::ALL.iter().position(|k| *k == TrackKind::OpenHat).unwrap_or(4);
            self.voices[open].choke(self.sr);
        }
        self.trig_counts[track] = self.trig_counts[track].wrapping_add(1);
    }

    #[inline]
    fn mix(&mut self) -> (f32, f32) {
        let sr = self.sr;
        let Self { project, voices, filters, pans, track_peaks, any_solo, playing_pattern, .. } = self;
        let sounds = &project.patterns[*playing_pattern].sounds;
        let mut drums = (0.0f32, 0.0f32);
        let mut synths = (0.0f32, 0.0f32);
        let mut delay_send = 0.0;
        let mut reverb_send = 0.0;
        for t in 0..TRACKS {
            let s = &sounds[t];
            let mut x = voices[t].next(s.engine, sr);
            if s.drive > 0.001 {
                let d = 1.0 + s.drive * 8.0;
                x += ((x * d).tanh() / d.tanh() - x) * s.drive;
            }
            x = filters[t].process(x, s.filter, sr) * s.level;
            if *any_solo && !project.solos[t] {
                x = 0.0;
            }
            track_peaks[t] = track_peaks[t].max(x.abs());
            delay_send += x * s.delay;
            reverb_send += x * s.reverb;
            let (gl, gr) = pans[t];
            let bus = if TrackKind::ALL[t].is_melodic() { &mut synths } else { &mut drums };
            bus.0 += x * gl;
            bus.1 += x * gr;
        }
        let m = project.master;
        let (dl, dr) = self.delay.process(delay_send, self.delay_len, m.delay_feedback * 0.92, self.delay_tone);
        let (rl, rr) = self.reverb.process(reverb_send, m.reverb_size, m.reverb_damp);
        let mut out = [
            drums.0 * m.drums + synths.0 * m.synths + dl * m.delay_level + rl * m.reverb_level,
            drums.1 * m.drums + synths.1 * m.synths + dr * m.delay_level + rr * m.reverb_level,
        ];
        for (c, o) in out.iter_mut().enumerate() {
            let mut v = self.master_filter[c].process(*o, m.filter, sr);
            if m.drive > 0.0 {
                let d = 1.0 + m.drive * 5.0;
                v += ((v * d).tanh() / d.tanh() - v) * m.drive;
            }
            v = limit(v * m.volume);
            if !v.is_finite() {
                v = 0.0;
            }
            self.peaks[c] = self.peaks[c].max(v.abs());
            *o = v;
        }
        // Oscilloscope: every second sample of the mono mix.
        self.scope_skip = !self.scope_skip;
        if self.scope_skip {
            let st = &self.status;
            st.scope[self.scope_pos % SCOPE_LEN].store(((out[0] + out[1]) * 0.5).to_bits(), Relaxed);
            self.scope_pos = (self.scope_pos + 1) % SCOPE_LEN;
        }
        (out[0], out[1])
    }
}

/// Render `bars` bars of the project (playing from step 1) to interleaved
/// stereo. Uses the same engine as live playback, so exports sound the same.
pub fn render_offline(project: &Project, sample_rate: f32, bars: u32) -> Vec<f32> {
    let mut engine = Engine::new(sample_rate, *project);
    engine.handle(Command::Play);
    let frames = (step_len_samples(project.bpm, sample_rate) * STEPS as f64 * f64::from(bars)).round() as usize;
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(1024) {
        engine.process_block(chunk);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Pattern, Step};
    use crate::sound::{PRESETS, SoundEngine};

    const SR: f32 = 48_000.0;
    const CLOSED_HAT: usize = 3;

    /// A project where only the given (track, step) cells are on, no effects.
    fn sparse(cells: &[(usize, usize)], swing: f32) -> Project {
        let mut p = Project::empty();
        p.bpm = 120.0;
        p.swing = swing;
        p.master.drive = 0.0;
        p.master.volume = 1.0;
        p.master.delay_level = 0.0;
        p.master.reverb_level = 0.0;
        p.patterns = [Pattern::default(); 2];
        for s in p.patterns.iter_mut().flat_map(|pat| pat.sounds.iter_mut()) {
            s.delay = 0.0;
            s.reverb = 0.0;
            s.drive = 0.0;
        }
        for &(track, step) in cells {
            p.patterns[0].steps[track][step] = Step { on: true, velocity: 127, note: 36 };
        }
        p
    }

    fn render_mono(p: &Project, frames: usize) -> Vec<f32> {
        let mut e = Engine::new(SR, *p);
        e.handle(Command::Play);
        let mut buf = vec![0.0f32; frames * 2];
        for chunk in buf.chunks_mut(512) {
            e.process_block(chunk);
        }
        buf.chunks(2).map(|f| f[0] + f[1]).collect()
    }

    fn max_abs(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    #[test]
    fn step_length() {
        assert_eq!(step_len_samples(120.0, 48_000.0), 6000.0);
        assert_eq!(step_len_samples(128.0, 48_000.0), 5625.0);
    }

    #[test]
    fn stopped_engine_is_silent() {
        let mut e = Engine::new(SR, Project::starter());
        let mut buf = vec![1.0f32; 4096];
        e.process_block(&mut buf);
        assert_eq!(max_abs(&buf), 0.0);
    }

    #[test]
    fn steps_land_on_exact_samples() {
        let out = render_mono(&sparse(&[(CLOSED_HAT, 0), (CLOSED_HAT, 8)], 0.5), 60_000);
        assert!(max_abs(&out[0..200]) > 0.01);
        assert!(max_abs(&out[30_000..47_999]) < 1e-3);
        assert!(max_abs(&out[48_000..48_100]) > 0.01);
    }

    #[test]
    fn swing_delays_odd_steps() {
        // Step 2 (index 1) with 60% swing: 6000 + 0.2 * 6000 = 7200.
        let out = render_mono(&sparse(&[(CLOSED_HAT, 1)], 0.6), 9000);
        assert!(max_abs(&out[0..7_199]) < 1e-3);
        assert!(max_abs(&out[7_200..7_300]) > 0.01);
    }

    #[test]
    fn rendering_is_deterministic_and_bounded() {
        let p = Project::starter();
        let a = render_offline(&p, SR, 2);
        let b = render_offline(&p, SR, 2);
        assert_eq!(a, b);
        assert_eq!(a.len(), (5625.0 * 16.0 * 2.0) as usize * 2);
        assert!(a.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(max_abs(&a) > 0.1, "starter groove should be audible");
    }

    #[test]
    fn every_preset_on_every_track_makes_bounded_sound() {
        for preset in PRESETS {
            let mut p = sparse(&[], 0.5);
            p.patterns[0].sounds[7].engine = preset.engine;
            p.patterns[0].sounds[7].params = preset.params();
            p.patterns[0].sounds[7].level = 1.0;
            let mut e = Engine::new(SR, p);
            e.handle(Command::Trigger { track: 7, velocity: 127, note: 36 });
            let mut buf = vec![0.0f32; 2 * 24_000];
            for chunk in buf.chunks_mut(512) {
                e.process_block(chunk);
            }
            assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{}", preset.name);
            assert!(max_abs(&buf) > 0.01, "{} is silent", preset.name);
        }
    }

    #[test]
    fn engines_can_be_swapped_per_track() {
        for engine in SoundEngine::ALL {
            let mut p = sparse(&[(0, 0)], 0.5);
            p.patterns[0].sounds[0] = crate::project::TrackSound::with_engine(engine);
            assert!(max_abs(&render_mono(&p, 8000)) > 0.01, "{engine:?}");
        }
    }

    #[test]
    fn pan_moves_sound_between_channels() {
        let mut p = sparse(&[], 0.5);
        p.patterns[0].sounds[0].pan = -1.0;
        let mut e = Engine::new(SR, p);
        e.handle(Command::Trigger { track: 0, velocity: 127, note: 36 });
        let mut buf = vec![0.0f32; 2 * 4000];
        e.process_block(&mut buf);
        let left = max_abs(&buf.iter().step_by(2).copied().collect::<Vec<_>>());
        let right = max_abs(&buf.iter().skip(1).step_by(2).copied().collect::<Vec<_>>());
        assert!(left > 0.05 && right < 1e-3, "left {left}, right {right}");
    }

    #[test]
    fn sends_feed_delay_and_reverb() {
        let mut p = sparse(&[], 0.5);
        p.patterns[0].sounds[1].delay = 1.0;
        p.master.delay_level = 1.0;
        let mut e = Engine::new(SR, p);
        e.handle(Command::Trigger { track: 1, velocity: 127, note: 36 });
        // 3/16 at 120 BPM = 18 000 samples: the echo arrives after the clap died away.
        let mut buf = vec![0.0f32; 2 * 30_000];
        for chunk in buf.chunks_mut(512) {
            e.process_block(chunk);
        }
        let echo = max_abs(&buf[2 * 18_000..2 * 20_000]);
        assert!(echo > 0.005, "echo {echo}");
    }

    #[test]
    fn solo_silences_other_tracks() {
        let mut p = sparse(&[(0, 0), (CLOSED_HAT, 0)], 0.5);
        p.solos[CLOSED_HAT] = true;
        let mut e = Engine::new(SR, p);
        let status = e.status();
        e.handle(Command::Play);
        let mut buf = vec![0.0f32; 2 * 2000];
        e.process_block(&mut buf);
        assert_eq!(status.track_peak(0), 0.0);
        assert!(status.track_peak(CLOSED_HAT) > 0.0);
        assert_eq!(status.triggers(0), 1, "soloing still triggers, it only silences");
    }

    #[test]
    fn pattern_switch_waits_for_the_bar() {
        let mut p = sparse(&[(0, 0)], 0.5);
        let mut e = Engine::new(SR, p);
        let status = e.status();
        e.handle(Command::Play);
        let mut buf = vec![0.0f32; 2 * 48_000];
        e.process_block(&mut buf);
        p.active_pattern = 1;
        e.handle(Command::SetProject(p));
        e.process_block(&mut buf[..2 * 47_000]);
        assert_eq!(status.pattern(), 0, "still in bar 1");
        e.process_block(&mut buf[..2 * 2000]);
        assert_eq!(status.pattern(), 1, "switched at the bar line");
    }

    #[test]
    fn each_pattern_plays_its_own_sounds() {
        // Kick on step 1 in both patterns; pattern B's kick sound is turned all the way down.
        let mut p = sparse(&[(0, 0)], 0.5);
        p.patterns[1].steps = p.patterns[0].steps;
        p.patterns[1].sounds[0].level = 0.0;
        let mut e = Engine::new(SR, p);
        let status = e.status();
        e.handle(Command::Play);
        let mut buf = vec![0.0f32; 2 * 2000];
        e.process_block(&mut buf);
        assert!(status.track_peak(0) > 0.05, "pattern A kick is audible");
        p.active_pattern = 1;
        e.handle(Command::SetProject(p));
        let mut rest = vec![0.0f32; 2 * (96_000 - 2000)];
        e.process_block(&mut rest); // to the bar line
        e.process_block(&mut buf);
        assert_eq!(status.pattern(), 1);
        assert_eq!(status.track_peak(0), 0.0, "pattern B uses its own (silent) kick sound");
        assert_eq!(status.triggers(0), 2, "the kick still triggered in bar 2");
    }

    #[test]
    fn previews_while_stopped_use_the_edited_pattern() {
        let mut p = sparse(&[], 0.5);
        p.patterns[1].sounds[0].level = 0.0;
        p.active_pattern = 1;
        let mut e = Engine::new(SR, sparse(&[], 0.5));
        let status = e.status();
        e.handle(Command::SetProject(p));
        e.handle(Command::Trigger { track: 0, velocity: 127, note: 36 });
        let mut buf = vec![0.0f32; 2 * 2000];
        e.process_block(&mut buf);
        assert_eq!(status.track_peak(0), 0.0, "B's silent kick, not A's");
    }

    #[test]
    fn muted_tracks_do_not_trigger() {
        let mut p = sparse(&[(0, 0)], 0.5);
        p.mutes[0] = true;
        assert_eq!(max_abs(&render_mono(&p, 4000)), 0.0);
    }

    #[test]
    fn status_reports_playhead_triggers_and_scope() {
        let mut e = Engine::new(SR, sparse(&[(0, 0)], 0.5));
        let status = e.status();
        e.handle(Command::Play);
        let mut buf = vec![0.0f32; 2 * 6100];
        e.process_block(&mut buf);
        assert!(status.playing());
        assert_eq!(status.step(), 1);
        assert_eq!(status.triggers(0), 1);
        let mut scope = [0.0f32; 256];
        status.scope(&mut scope);
        assert!(scope.iter().any(|v| *v != 0.0));
        e.handle(Command::Stop);
        e.process_block(&mut buf[..2]);
        assert!(!status.playing());
    }
}
