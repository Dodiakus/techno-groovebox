//! The song data: tempo, two 16-step patterns, track sounds and master settings.
//! `Copy` so the whole project can be handed to the audio thread without
//! allocating.

use serde::{Deserialize, Serialize};

use crate::sound::{SoundEngine, ch, preset};

pub const STEPS: usize = 16;
pub const TRACKS: usize = 8;
/// Parameter slots per track (the synth uses all of them).
pub const MAX_PARAMS: usize = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackKind {
    Kick,
    Clap,
    Snare,
    ClosedHat,
    OpenHat,
    Perc,
    Bass,
    Synth,
}

impl TrackKind {
    pub const ALL: [TrackKind; TRACKS] = [
        TrackKind::Kick,
        TrackKind::Clap,
        TrackKind::Snare,
        TrackKind::ClosedHat,
        TrackKind::OpenHat,
        TrackKind::Perc,
        TrackKind::Bass,
        TrackKind::Synth,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Kick => "Kick",
            Self::Clap => "Clap",
            Self::Snare => "Snare",
            Self::ClosedHat => "Closed hat",
            Self::OpenHat => "Open hat",
            Self::Perc => "Perc",
            Self::Bass => "Bass",
            Self::Synth => "Synth",
        }
    }

    pub fn default_engine(self) -> SoundEngine {
        match self {
            Self::Kick => SoundEngine::Kick,
            Self::Clap => SoundEngine::Clap,
            Self::Snare => SoundEngine::Snare,
            Self::ClosedHat | Self::OpenHat => SoundEngine::Hat,
            Self::Perc => SoundEngine::Perc,
            Self::Bass | Self::Synth => SoundEngine::Synth,
        }
    }

    pub fn default_preset(self) -> &'static str {
        match self {
            Self::Kick => "Punch 909",
            Self::Clap => "909 Clap",
            Self::Snare => "Rim Shot",
            Self::ClosedHat => "Closed Tight",
            Self::OpenHat => "Open 909",
            Self::Perc => "Conga",
            Self::Bass => "Rolling Bass",
            Self::Synth => "Dub Stab",
        }
    }

    /// Bass and synth go to the "synths" fader; everything else is drums.
    pub fn is_melodic(self) -> bool {
        matches!(self, Self::Bass | Self::Synth)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub on: bool,
    /// 1..=127 (>= 110 counts as an accent on the synth).
    pub velocity: u8,
    /// MIDI note, used by pitched engines (synth, FM perc).
    pub note: u8,
}

impl Default for Step {
    fn default() -> Self {
        Self { on: false, velocity: 100, note: 36 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackSound {
    pub engine: SoundEngine,
    /// Engine parameters, 0..=1 (see `SoundEngine::params`).
    pub params: [f32; MAX_PARAMS],
    /// 0..=1
    pub level: f32,
    /// -1 (left) ..= 1 (right)
    pub pan: f32,
    /// Saturation, 0..=1.
    pub drive: f32,
    /// DJ filter, -1 (low-pass) ..= 0 (off) ..= 1 (high-pass).
    pub filter: f32,
    /// Delay send, 0..=1.
    pub delay: f32,
    /// Reverb send, 0..=1.
    pub reverb: f32,
}

impl TrackSound {
    /// A track sound using `engine` with its default parameters.
    pub fn with_engine(engine: SoundEngine) -> Self {
        Self {
            engine,
            params: engine.defaults(),
            level: 0.75,
            pan: 0.0,
            drive: 0.0,
            filter: 0.0,
            delay: 0.0,
            reverb: 0.0,
        }
    }

    /// The default sound for a track (engine, preset, mix settings).
    pub fn for_kind(kind: TrackKind) -> Self {
        let engine = kind.default_engine();
        let mut s = Self::with_engine(engine);
        if let Some(p) = preset(engine, kind.default_preset()) {
            s.params = p.params();
        }
        let (level, pan, drive, delay, reverb) = match kind {
            TrackKind::Kick => (0.9, 0.0, 0.15, 0.0, 0.0),
            TrackKind::Clap => (0.7, 0.0, 0.0, 0.05, 0.18),
            TrackKind::Snare => (0.55, -0.15, 0.0, 0.1, 0.1),
            TrackKind::ClosedHat => (0.5, 0.15, 0.0, 0.0, 0.05),
            TrackKind::OpenHat => (0.45, -0.1, 0.0, 0.0, 0.08),
            TrackKind::Perc => (0.55, 0.3, 0.0, 0.25, 0.12),
            TrackKind::Bass => (0.75, 0.0, 0.1, 0.0, 0.0),
            TrackKind::Synth => (0.55, 0.0, 0.0, 0.4, 0.35),
        };
        s.level = level;
        s.pan = pan;
        s.drive = drive;
        s.delay = delay;
        s.reverb = reverb;
        s
    }
}

/// One pattern: its steps and its own sound for every track, so pattern A
/// and B can sound different.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub steps: [[Step; STEPS]; TRACKS],
    pub sounds: [TrackSound; TRACKS],
}

impl Default for Pattern {
    fn default() -> Self {
        Self { steps: [[Step::default(); STEPS]; TRACKS], sounds: TrackKind::ALL.map(TrackSound::for_kind) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Master {
    /// DJ filter, -1..=1.
    pub filter: f32,
    pub drive: f32,
    pub volume: f32,
    /// Drum tracks level.
    pub drums: f32,
    /// Bass + synth level.
    pub synths: f32,
    /// Choice of `sound::DELAY_TIME_NAMES`, normalized.
    pub delay_time: f32,
    pub delay_feedback: f32,
    /// Brightness of the repeats.
    pub delay_tone: f32,
    pub delay_level: f32,
    pub reverb_size: f32,
    pub reverb_damp: f32,
    pub reverb_level: f32,
}

impl Default for Master {
    fn default() -> Self {
        Self {
            filter: 0.0,
            drive: 0.15,
            volume: 0.8,
            drums: 0.9,
            synths: 0.85,
            delay_time: ch(2, 6),
            delay_feedback: 0.45,
            delay_tone: 0.55,
            delay_level: 0.6,
            reverb_size: 0.6,
            reverb_damp: 0.5,
            reverb_level: 0.6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub bpm: f32,
    /// MPC-style swing: 0.5 = straight, 0.75 = heavy.
    pub swing: f32,
    /// Pattern A and B, each with its own sounds.
    pub patterns: [Pattern; 2],
    /// Which pattern plays (switches at the next bar) and is being edited.
    pub active_pattern: usize,
    pub master: Master,
    /// Mute and solo are performance switches shared by both patterns.
    pub mutes: [bool; TRACKS],
    pub solos: [bool; TRACKS],
}

impl Project {
    /// An empty project at 128 BPM with the default sounds.
    pub fn empty() -> Self {
        Self {
            bpm: 128.0,
            swing: 0.5,
            patterns: [Pattern::default(); 2],
            active_pattern: 0,
            master: Master::default(),
            mutes: [false; TRACKS],
            solos: [false; TRACKS],
        }
    }

    /// Sound of a track in the pattern being edited.
    pub fn sound(&self, track: usize) -> &TrackSound {
        &self.patterns[self.active_pattern.min(1)].sounds[track]
    }

    pub fn sound_mut(&mut self, track: usize) -> &mut TrackSound {
        &mut self.patterns[self.active_pattern.min(1)].sounds[track]
    }

    /// A starter techno groove in A minor. Pattern B adds variation.
    pub fn starter() -> Self {
        let mut p = Self::empty();
        let on = |vel: u8, note: u8| Step { on: true, velocity: vel, note };
        let a = &mut p.patterns[0].steps;
        for s in [0, 4, 8, 12] {
            a[0][s] = on(120, 36);
        }
        for s in [4, 12] {
            a[1][s] = on(105, 36);
        }
        a[2][7] = on(70, 36);
        a[2][13] = on(55, 36);
        for s in [1, 3, 5, 7, 9, 11, 13, 15] {
            a[3][s] = on(70, 36);
        }
        for s in [2, 6, 10, 14] {
            a[4][s] = on(90, 36);
        }
        a[5][3] = on(85, 36);
        a[5][10] = on(80, 43);
        for (s, note) in [(2, 33), (3, 33), (6, 33), (7, 36), (10, 33), (11, 33), (14, 31), (15, 33)] {
            a[6][s] = on(100, note);
        }
        a[7][3] = on(100, 33);
        a[7][11] = on(90, 33);

        let mut b = p.patterns[0];
        b.steps[1][15] = on(80, 36);
        b.steps[0][14] = on(90, 36);
        for s in 0..STEPS {
            if !b.steps[3][s].on {
                b.steps[3][s] = on(55, 36);
            }
        }
        b.steps[5][7] = on(75, 40);
        b.steps[5][14] = on(70, 31);
        b.steps[6][14] = on(115, 38);
        b.steps[7][14] = on(85, 31);
        p.patterns[1] = b;
        p
    }

    /// Clamp everything to valid ranges (after loading a file).
    pub fn sanitize(&mut self) {
        self.bpm = finite_or(self.bpm, 128.0).clamp(60.0, 200.0);
        self.swing = finite_or(self.swing, 0.5).clamp(0.5, 0.75);
        self.active_pattern = self.active_pattern.min(1);
        for s in self.patterns.iter_mut().flat_map(|p| p.sounds.iter_mut()) {
            for v in &mut s.params {
                *v = finite_or(*v, 0.5).clamp(0.0, 1.0);
            }
            for v in [&mut s.level, &mut s.drive, &mut s.delay, &mut s.reverb] {
                *v = finite_or(*v, 0.0).clamp(0.0, 1.0);
            }
            s.pan = finite_or(s.pan, 0.0).clamp(-1.0, 1.0);
            s.filter = finite_or(s.filter, 0.0).clamp(-1.0, 1.0);
        }
        for pat in &mut self.patterns {
            for track in &mut pat.steps {
                for step in track.iter_mut() {
                    step.velocity = step.velocity.clamp(1, 127);
                    step.note = step.note.clamp(12, 96);
                }
            }
        }
        let m = &mut self.master;
        m.filter = finite_or(m.filter, 0.0).clamp(-1.0, 1.0);
        for v in [
            &mut m.drive,
            &mut m.volume,
            &mut m.drums,
            &mut m.synths,
            &mut m.delay_time,
            &mut m.delay_feedback,
            &mut m.delay_tone,
            &mut m.delay_level,
            &mut m.reverb_size,
            &mut m.reverb_damp,
            &mut m.reverb_level,
        ] {
            *v = finite_or(*v, 0.5).clamp(0.0, 1.0);
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        Self::starter()
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

/// "C2", "A#1", ... (MIDI note 36 = C2).
pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let octave = i32::from(note) / 12 - 1;
    format!("{}{}", NAMES[usize::from(note % 12)], octave)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names() {
        assert_eq!(note_name(36), "C2");
        assert_eq!(note_name(33), "A1");
        assert_eq!(note_name(61), "C#4");
    }

    #[test]
    fn default_sounds_use_their_presets() {
        let p = Project::starter();
        for pattern in &p.patterns {
            for (kind, s) in TrackKind::ALL.iter().zip(&pattern.sounds) {
                assert_eq!(s.engine, kind.default_engine());
                assert_eq!(crate::sound::matching_preset(s.engine, &s.params), Some(kind.default_preset()));
            }
        }
        assert_ne!(p.patterns[0], p.patterns[1]);
    }

    #[test]
    fn patterns_have_their_own_sounds() {
        let mut p = Project::starter();
        p.active_pattern = 0;
        p.sound_mut(6).params[0] = 0.9;
        assert_eq!(p.patterns[0].sounds[6].params[0], 0.9);
        assert_ne!(p.patterns[1].sounds[6].params[0], 0.9, "pattern B keeps its sound");
        p.active_pattern = 1;
        assert_ne!(p.sound(6).params[0], 0.9);
    }

    #[test]
    fn sanitize_clamps_bad_values() {
        let mut p = Project::starter();
        p.bpm = f32::NAN;
        p.swing = 2.0;
        p.active_pattern = 7;
        p.patterns[0].sounds[0].params[0] = -3.0;
        p.patterns[1].sounds[1].pan = 9.0;
        p.patterns[0].steps[0][0].velocity = 0;
        p.master.reverb_size = f32::INFINITY;
        p.sanitize();
        assert_eq!(p.bpm, 128.0);
        assert_eq!(p.swing, 0.75);
        assert_eq!(p.active_pattern, 1);
        assert_eq!(p.patterns[0].sounds[0].params[0], 0.0);
        assert_eq!(p.patterns[1].sounds[1].pan, 1.0);
        assert_eq!(p.patterns[0].steps[0][0].velocity, 1);
        assert_eq!(p.master.reverb_size, 0.5);
    }
}
