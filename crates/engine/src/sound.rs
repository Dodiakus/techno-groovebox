//! Sound engines, their parameters and factory presets.
//!
//! Every track holds a [`SoundEngine`] and up to [`MAX_PARAMS`] normalized
//! (0..=1) parameter values. [`ParamSpec`] says what each value means, how to
//! map it to real units and how to show it.

use serde::{Deserialize, Serialize};

use crate::project::MAX_PARAMS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SoundEngine {
    Kick,
    Snare,
    Clap,
    Hat,
    Perc,
    Synth,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unit {
    Hz,
    Ms,
    Percent,
    Cents,
    Times,
    Steps,
    Octaves,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scale {
    Lin(f32, f32),
    Exp(f32, f32),
    Choice(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy)]
pub struct ParamSpec {
    pub name: &'static str,
    /// Section in the editor ("Pitch", "Filter", ...).
    pub group: &'static str,
    pub default: f32,
    pub scale: Scale,
    pub unit: Unit,
}

const fn p(name: &'static str, group: &'static str, default: f32, scale: Scale, unit: Unit) -> ParamSpec {
    ParamSpec { name, group, default, scale, unit }
}

/// Index of a choice for a normalized value.
pub fn choice_index(v: f32, n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    ((v.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize).min(n - 1)
}

/// Normalized value of choice `i` out of `n` (for presets).
pub const fn ch(i: usize, n: usize) -> f32 {
    i as f32 / (n - 1) as f32
}

impl ParamSpec {
    /// Real value (Hz, ms, ...) for a normalized value. Choices return the index.
    pub fn value(&self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        match self.scale {
            Scale::Lin(min, max) => min + (max - min) * v,
            Scale::Exp(min, max) => min * (max / min).powf(v),
            Scale::Choice(opts) => choice_index(v, opts.len()) as f32,
        }
    }

    pub fn choices(&self) -> Option<&'static [&'static str]> {
        match self.scale {
            Scale::Choice(o) => Some(o),
            _ => None,
        }
    }

    pub fn display(&self, v: f32) -> String {
        if let Scale::Choice(opts) = self.scale {
            return opts[choice_index(v, opts.len())].to_string();
        }
        let x = self.value(v);
        match self.unit {
            Unit::Hz if x >= 1000.0 => format!("{:.1} kHz", x / 1000.0),
            Unit::Hz if x < 10.0 => format!("{x:.2} Hz"),
            Unit::Hz => format!("{x:.0} Hz"),
            Unit::Ms if x >= 1000.0 => format!("{:.2} s", x / 1000.0),
            Unit::Ms if x < 10.0 => format!("{x:.1} ms"),
            Unit::Ms => format!("{x:.0} ms"),
            Unit::Percent => format!("{:.0}%", x * 100.0),
            Unit::Cents => format!("{x:.0} ct"),
            Unit::Times => format!("{x:.1}x"),
            Unit::Steps => format!("{x:.2} steps"),
            Unit::Octaves => format!("{x:.1} oct"),
            Unit::Plain => format!("{x:.1}"),
        }
    }
}

const PCT: Scale = Scale::Lin(0.0, 1.0);

pub const WAVES: &[&str] = &["Saw", "Square", "Pulse", "Triangle", "Sine"];
pub const OCTAVES: &[&str] = &["-2", "-1", "0", "+1", "+2"];
pub const FILTERS: &[&str] = &["Low-pass", "Band-pass", "High-pass"];
pub const CHORDS: &[&str] = &["Off", "Octave", "Fifth", "Minor", "Major", "Minor 7", "Sus 4", "Minor 9"];
pub const CHORD_NOTES: [&[i32]; 8] =
    [&[0], &[0, 12], &[0, 7], &[0, 3, 7], &[0, 4, 7], &[0, 3, 7, 10], &[0, 5, 7], &[0, 3, 10, 14]];
pub const FM_RATIO_NAMES: &[&str] = &["0.5", "1", "1.41", "2", "2.76", "3.5", "5", "7"];
pub const FM_RATIOS: [f32; 8] = [0.5, 1.0, 1.414, 2.0, 2.76, 3.5, 5.0, 7.0];
pub const BURSTS: &[&str] = &["1", "2", "3", "4", "5"];
/// Master delay time choices, in 16th-note steps.
pub const DELAY_TIME_NAMES: &[&str] = &["1/16", "1/8", "3/16", "1/4", "3/8", "1/2"];
pub const DELAY_TIME_STEPS: [f32; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0];

const KICK: &[ParamSpec] = &[
    p("Tune", "Pitch", 0.45, Scale::Exp(30.0, 90.0), Unit::Hz),
    p("Pitch amount", "Pitch", 0.4, Scale::Lin(1.0, 8.0), Unit::Times),
    p("Pitch decay", "Pitch", 0.35, Scale::Exp(5.0, 150.0), Unit::Ms),
    p("Decay", "Body", 0.45, Scale::Exp(60.0, 2000.0), Unit::Ms),
    p("Click", "Body", 0.35, PCT, Unit::Percent),
    p("Tone", "Body", 0.75, Scale::Exp(300.0, 12000.0), Unit::Hz),
    p("Tail", "Body", 0.0, PCT, Unit::Percent),
];

const SNARE: &[ParamSpec] = &[
    p("Tune", "Body", 0.4, Scale::Exp(100.0, 400.0), Unit::Hz),
    p("Body decay", "Body", 0.35, Scale::Exp(20.0, 500.0), Unit::Ms),
    p("Body", "Body", 0.6, PCT, Unit::Percent),
    p("Snap", "Body", 0.5, PCT, Unit::Percent),
    p("Noise", "Noise", 0.7, PCT, Unit::Percent),
    p("Noise tone", "Noise", 0.55, Scale::Exp(800.0, 12000.0), Unit::Hz),
    p("Noise decay", "Noise", 0.4, Scale::Exp(30.0, 800.0), Unit::Ms),
];

const CLAP: &[ParamSpec] = &[
    p("Tone", "Tone", 0.45, Scale::Exp(500.0, 5000.0), Unit::Hz),
    p("Width", "Tone", 0.5, PCT, Unit::Percent),
    p("Decay", "Shape", 0.35, Scale::Exp(40.0, 1200.0), Unit::Ms),
    p("Snap", "Shape", 0.6, PCT, Unit::Percent),
    p("Spread", "Shape", 0.45, Scale::Exp(4.0, 30.0), Unit::Ms),
    p("Bursts", "Shape", 0.5, Scale::Choice(BURSTS), Unit::Plain),
];

const HAT: &[ParamSpec] = &[
    p("Tone", "Tone", 0.5, Scale::Lin(0.6, 2.4), Unit::Times),
    p("Decay", "Shape", 0.2, Scale::Exp(8.0, 1500.0), Unit::Ms),
    p("Metal", "Tone", 0.4, PCT, Unit::Percent),
    p("Bright", "Tone", 0.55, Scale::Exp(2000.0, 14000.0), Unit::Hz),
    p("Resonance", "Tone", 0.2, PCT, Unit::Percent),
    p("Swell", "Shape", 0.0, Scale::Exp(0.1, 40.0), Unit::Ms),
];

const PERC: &[ParamSpec] = &[
    p("Pitch", "Pitch", 0.35, Scale::Exp(40.0, 2000.0), Unit::Hz),
    p("Pitch env", "Pitch", 0.3, Scale::Lin(0.0, 4.0), Unit::Octaves),
    p("Env decay", "Pitch", 0.3, Scale::Exp(3.0, 300.0), Unit::Ms),
    p("FM ratio", "FM", ch(3, 8), Scale::Choice(FM_RATIO_NAMES), Unit::Plain),
    p("FM amount", "FM", 0.3, Scale::Lin(0.0, 10.0), Unit::Plain),
    p("FM decay", "FM", 0.3, Scale::Exp(5.0, 1000.0), Unit::Ms),
    p("Decay", "Amp", 0.35, Scale::Exp(20.0, 2000.0), Unit::Ms),
    p("Noise", "Amp", 0.05, PCT, Unit::Percent),
];

/// Indices into the synth's parameters.
pub mod synth {
    pub const WAVE: usize = 0;
    pub const OCTAVE: usize = 1;
    pub const OSC2: usize = 2;
    pub const DETUNE: usize = 3;
    pub const SUB: usize = 4;
    pub const NOISE: usize = 5;
    pub const FILTER: usize = 6;
    pub const CUTOFF: usize = 7;
    pub const RESONANCE: usize = 8;
    pub const ENV_AMOUNT: usize = 9;
    pub const FILTER_DECAY: usize = 10;
    pub const ATTACK: usize = 11;
    pub const DECAY: usize = 12;
    pub const SUSTAIN: usize = 13;
    pub const RELEASE: usize = 14;
    pub const GATE: usize = 15;
    pub const GLIDE: usize = 16;
    pub const CHORD: usize = 17;
    pub const ACCENT: usize = 18;
    pub const LFO_RATE: usize = 19;
    pub const LFO_CUTOFF: usize = 20;
    pub const VIBRATO: usize = 21;
}

const SYNTH: &[ParamSpec] = &[
    p("Wave", "Oscillators", 0.0, Scale::Choice(WAVES), Unit::Plain),
    p("Octave", "Oscillators", ch(2, 5), Scale::Choice(OCTAVES), Unit::Plain),
    p("Osc 2", "Oscillators", 0.0, PCT, Unit::Percent),
    p("Detune", "Oscillators", 0.3, Scale::Lin(0.0, 50.0), Unit::Cents),
    p("Sub", "Oscillators", 0.3, PCT, Unit::Percent),
    p("Noise", "Oscillators", 0.0, PCT, Unit::Percent),
    p("Type", "Filter", 0.0, Scale::Choice(FILTERS), Unit::Plain),
    p("Cutoff", "Filter", 0.35, Scale::Exp(30.0, 16000.0), Unit::Hz),
    p("Resonance", "Filter", 0.35, PCT, Unit::Percent),
    p("Env amount", "Filter", 0.4, Scale::Lin(0.0, 6.0), Unit::Octaves),
    p("Env decay", "Filter", 0.3, Scale::Exp(10.0, 2000.0), Unit::Ms),
    p("Attack", "Envelope", 0.0, Scale::Exp(1.0, 2000.0), Unit::Ms),
    p("Decay", "Envelope", 0.4, Scale::Exp(10.0, 3000.0), Unit::Ms),
    p("Sustain", "Envelope", 0.6, PCT, Unit::Percent),
    p("Release", "Envelope", 0.15, Scale::Exp(5.0, 3000.0), Unit::Ms),
    p("Gate", "Envelope", 0.486, Scale::Exp(0.1, 4.0), Unit::Steps),
    p("Glide", "Modulation", 0.0, Scale::Lin(0.0, 500.0), Unit::Ms),
    p("Chord", "Modulation", 0.0, Scale::Choice(CHORDS), Unit::Plain),
    p("Accent", "Modulation", 0.4, PCT, Unit::Percent),
    p("LFO rate", "Modulation", 0.4, Scale::Exp(0.05, 20.0), Unit::Hz),
    p("LFO > cutoff", "Modulation", 0.0, PCT, Unit::Percent),
    p("Vibrato", "Modulation", 0.0, PCT, Unit::Percent),
];

impl SoundEngine {
    pub const ALL: [SoundEngine; 6] =
        [SoundEngine::Kick, SoundEngine::Snare, SoundEngine::Clap, SoundEngine::Hat, SoundEngine::Perc, SoundEngine::Synth];

    pub fn name(self) -> &'static str {
        match self {
            Self::Kick => "Kick drum",
            Self::Snare => "Snare / rim",
            Self::Clap => "Clap",
            Self::Hat => "Hi-hat / cymbal",
            Self::Perc => "FM percussion",
            Self::Synth => "Synth",
        }
    }

    pub fn params(self) -> &'static [ParamSpec] {
        match self {
            Self::Kick => KICK,
            Self::Snare => SNARE,
            Self::Clap => CLAP,
            Self::Hat => HAT,
            Self::Perc => PERC,
            Self::Synth => SYNTH,
        }
    }

    /// The three parameters on the controller's HI / MID / LOW knobs.
    pub fn macros(self) -> [usize; 3] {
        match self {
            Self::Kick => [0, 3, 5],
            Self::Snare => [0, 6, 4],
            Self::Clap => [0, 2, 3],
            Self::Hat => [0, 1, 2],
            Self::Perc => [0, 4, 6],
            Self::Synth => [synth::CUTOFF, synth::RESONANCE, synth::ENV_AMOUNT],
        }
    }

    /// Whether step notes change the pitch.
    pub fn is_pitched(self) -> bool {
        matches!(self, Self::Synth | Self::Perc)
    }

    pub fn defaults(self) -> [f32; MAX_PARAMS] {
        let mut out = [0.0; MAX_PARAMS];
        for (o, spec) in out.iter_mut().zip(self.params()) {
            *o = spec.default;
        }
        out
    }
}

pub struct Preset {
    pub name: &'static str,
    pub engine: SoundEngine,
    values: &'static [(usize, f32)],
}

impl Preset {
    pub fn params(&self) -> [f32; MAX_PARAMS] {
        let mut out = self.engine.defaults();
        for &(i, v) in self.values {
            out[i] = v;
        }
        out
    }
}

const fn pre(name: &'static str, engine: SoundEngine, values: &'static [(usize, f32)]) -> Preset {
    Preset { name, engine, values }
}

use SoundEngine as E;
use synth as s;

pub const PRESETS: &[Preset] = &[
    pre("Punch 909", E::Kick, &[]),
    pre("Boom 808", E::Kick, &[(0, 0.35), (1, 0.3), (2, 0.45), (3, 0.8), (4, 0.1), (5, 0.55), (6, 0.2)]),
    pre("Rumble", E::Kick, &[(0, 0.3), (1, 0.45), (2, 0.4), (3, 0.65), (4, 0.2), (5, 0.45), (6, 0.85)]),
    pre("Hard", E::Kick, &[(0, 0.55), (1, 0.75), (2, 0.25), (3, 0.5), (4, 0.7), (5, 0.95)]),
    pre("Tick", E::Kick, &[(0, 0.7), (1, 0.5), (2, 0.15), (3, 0.15), (4, 0.8), (5, 1.0)]),
    pre("909 Snare", E::Snare, &[]),
    pre("Rim Shot", E::Snare, &[(0, 0.75), (1, 0.1), (2, 0.9), (3, 0.2), (4, 0.25), (5, 0.8), (6, 0.08)]),
    pre("Noise Snare", E::Snare, &[(2, 0.2), (4, 1.0), (5, 0.5), (6, 0.5)]),
    pre("Fat Snare", E::Snare, &[(0, 0.25), (1, 0.5), (2, 0.8), (4, 0.7), (5, 0.4), (6, 0.55)]),
    pre("909 Clap", E::Clap, &[]),
    pre("Wide Clap", E::Clap, &[(1, 0.9), (2, 0.6), (4, 0.7), (5, 0.75)]),
    pre("Tight Clap", E::Clap, &[(2, 0.15), (4, 0.25), (5, 0.25)]),
    pre("Big Hall Clap", E::Clap, &[(0, 0.3), (2, 0.9), (3, 0.4)]),
    pre("Closed Tight", E::Hat, &[]),
    pre("Closed Metal", E::Hat, &[(0, 0.6), (1, 0.22), (2, 0.85)]),
    pre("Open 909", E::Hat, &[(1, 0.62), (2, 0.45), (3, 0.55)]),
    pre("Shaker", E::Hat, &[(1, 0.3), (2, 0.0), (3, 0.75), (5, 0.55)]),
    pre("Ride", E::Hat, &[(0, 0.3), (1, 0.85), (2, 0.9), (3, 0.45), (4, 0.4)]),
    pre("Conga", E::Perc, &[(0, 0.38), (1, 0.2), (2, 0.2), (4, 0.1), (6, 0.25)]),
    pre("Low Tom", E::Perc, &[(0, 0.22), (1, 0.35), (2, 0.35), (4, 0.05), (6, 0.4)]),
    pre("Metal Blip", E::Perc, &[(0, 0.7), (3, ch(6, 8)), (4, 0.6), (5, 0.2), (6, 0.2)]),
    pre("Cowbell", E::Perc, &[(0, 0.55), (1, 0.0), (3, ch(2, 8)), (4, 0.45), (5, 0.4), (6, 0.3)]),
    pre("Zap", E::Perc, &[(0, 0.5), (1, 1.0), (2, 0.2), (4, 0.0), (6, 0.15)]),
    pre(
        "Rolling Bass",
        E::Synth,
        &[
            (s::SUB, 0.4),
            (s::CUTOFF, 0.3),
            (s::RESONANCE, 0.35),
            (s::ENV_AMOUNT, 0.45),
            (s::FILTER_DECAY, 0.25),
            (s::DECAY, 0.35),
            (s::SUSTAIN, 0.5),
            (s::RELEASE, 0.12),
            (s::GATE, 0.45),
        ],
    ),
    pre(
        "Acid 303",
        E::Synth,
        &[
            (s::SUB, 0.0),
            (s::CUTOFF, 0.22),
            (s::RESONANCE, 0.85),
            (s::ENV_AMOUNT, 0.7),
            (s::FILTER_DECAY, 0.3),
            (s::DECAY, 0.5),
            (s::SUSTAIN, 0.7),
            (s::GATE, 0.5),
            (s::GLIDE, 0.12),
            (s::ACCENT, 0.85),
        ],
    ),
    pre(
        "Reese",
        E::Synth,
        &[
            (s::OSC2, 0.9),
            (s::DETUNE, 0.6),
            (s::SUB, 0.3),
            (s::CUTOFF, 0.4),
            (s::RESONANCE, 0.2),
            (s::ENV_AMOUNT, 0.1),
            (s::ATTACK, 0.05),
            (s::SUSTAIN, 0.9),
            (s::GATE, 0.9),
            (s::LFO_RATE, 0.2),
            (s::LFO_CUTOFF, 0.15),
        ],
    ),
    pre(
        "Sub Bass",
        E::Synth,
        &[(s::WAVE, ch(4, 5)), (s::SUB, 0.5), (s::CUTOFF, 0.6), (s::ENV_AMOUNT, 0.0), (s::SUSTAIN, 0.9), (s::GATE, 0.7)],
    ),
    pre(
        "Dub Stab",
        E::Synth,
        &[
            (s::OCTAVE, ch(3, 5)),
            (s::SUB, 0.0),
            (s::CUTOFF, 0.45),
            (s::RESONANCE, 0.3),
            (s::ENV_AMOUNT, 0.35),
            (s::FILTER_DECAY, 0.25),
            (s::DECAY, 0.25),
            (s::SUSTAIN, 0.0),
            (s::RELEASE, 0.25),
            (s::GATE, 0.3),
            (s::CHORD, ch(5, 8)),
        ],
    ),
    pre(
        "Chord Pluck",
        E::Synth,
        &[
            (s::WAVE, ch(1, 5)),
            (s::OCTAVE, ch(3, 5)),
            (s::SUB, 0.0),
            (s::CUTOFF, 0.5),
            (s::ENV_AMOUNT, 0.5),
            (s::FILTER_DECAY, 0.15),
            (s::DECAY, 0.2),
            (s::SUSTAIN, 0.0),
            (s::RELEASE, 0.2),
            (s::CHORD, 1.0),
        ],
    ),
    pre(
        "Hoover Lead",
        E::Synth,
        &[
            (s::WAVE, ch(2, 5)),
            (s::OCTAVE, ch(3, 5)),
            (s::OSC2, 0.7),
            (s::DETUNE, 0.8),
            (s::SUB, 0.0),
            (s::CUTOFF, 0.7),
            (s::SUSTAIN, 0.8),
            (s::GATE, 0.8),
            (s::GLIDE, 0.4),
            (s::VIBRATO, 0.3),
        ],
    ),
    pre(
        "Warm Pad",
        E::Synth,
        &[
            (s::OCTAVE, ch(3, 5)),
            (s::OSC2, 0.6),
            (s::DETUNE, 0.4),
            (s::SUB, 0.0),
            (s::CUTOFF, 0.45),
            (s::ENV_AMOUNT, 0.1),
            (s::ATTACK, 0.6),
            (s::SUSTAIN, 0.8),
            (s::RELEASE, 0.6),
            (s::GATE, 1.0),
            (s::CHORD, ch(5, 8)),
            (s::LFO_RATE, 0.3),
            (s::LFO_CUTOFF, 0.2),
        ],
    ),
];

pub fn presets_for(engine: SoundEngine) -> impl Iterator<Item = &'static Preset> {
    PRESETS.iter().filter(move |p| p.engine == engine)
}

pub fn preset(engine: SoundEngine, name: &str) -> Option<&'static Preset> {
    presets_for(engine).find(|p| p.name == name)
}

/// Name of the factory preset whose values match `params`, if any.
pub fn matching_preset(engine: SoundEngine, params: &[f32; MAX_PARAMS]) -> Option<&'static str> {
    let n = engine.params().len();
    presets_for(engine).find(|p| p.params()[..n].iter().zip(&params[..n]).all(|(a, b)| (a - b).abs() < 1e-4)).map(|p| p.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_fit_and_defaults_are_normalized() {
        for e in SoundEngine::ALL {
            let specs = e.params();
            assert!(specs.len() <= MAX_PARAMS, "{e:?}");
            assert!(specs.iter().all(|s| (0.0..=1.0).contains(&s.default)), "{e:?}");
            assert!(e.macros().iter().all(|m| *m < specs.len()), "{e:?}");
        }
    }

    #[test]
    fn presets_are_valid() {
        for pr in PRESETS {
            let n = pr.engine.params().len();
            for &(i, v) in pr.values {
                assert!(i < n, "{}: param {i}", pr.name);
                assert!((0.0..=1.0).contains(&v), "{}: value {v}", pr.name);
            }
            assert_eq!(matching_preset(pr.engine, &pr.params()), Some(pr.name), "{}", pr.name);
        }
        assert!(PRESETS.len() >= 30);
    }

    #[test]
    fn value_mapping_and_display() {
        let tune = &KICK[0];
        assert!((tune.value(0.0) - 30.0).abs() < 1e-3);
        assert!((tune.value(1.0) - 90.0).abs() < 1e-3);
        assert_eq!(SYNTH[synth::WAVE].display(ch(3, 5)), "Triangle");
        assert_eq!(SYNTH[synth::CHORD].display(ch(5, 8)), "Minor 7");
        assert_eq!(SYNTH[synth::CUTOFF].display(1.0), "16.0 kHz");
        assert_eq!(KICK[4].display(0.5), "50%");
        assert_eq!(choice_index(0.49, 3), 1);
    }
}
