//! Synthesized instruments. Parameters are normalized (0..=1) and mapped via
//! the engine's [`ParamSpec`](crate::sound::ParamSpec) table.

use std::f32::consts::TAU;

use crate::dsp::{Noise, Svf, decay_coef, poly_blep};
use crate::project::MAX_PARAMS;
use crate::sound::{CHORD_NOTES, FM_RATIOS, SoundEngine, choice_index, synth};

pub type Params = [f32; MAX_PARAMS];
const SILENT: f32 = 1e-4;

fn val(engine: SoundEngine, p: &Params, i: usize) -> f32 {
    engine.params()[i].value(p[i])
}

fn midi_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

/// Sine kick: pitch sweep, click, tone filter and an optional long tail.
#[derive(Debug, Clone)]
pub struct Kick {
    phase: f32,
    amp: f32,
    amp_coef: f32,
    tail: f32,
    tail_coef: f32,
    penv: f32,
    pcoef: f32,
    click: f32,
    click_coef: f32,
    click_amt: f32,
    base: f32,
    pamt: f32,
    tone: f32,
    vel: f32,
    svf: Svf,
    noise: Noise,
}

impl Kick {
    pub fn new() -> Self {
        Self {
            phase: 0.0,
            amp: 0.0,
            amp_coef: 0.0,
            tail: 0.0,
            tail_coef: 0.0,
            penv: 0.0,
            pcoef: 0.0,
            click: 0.0,
            click_coef: 0.0,
            click_amt: 0.0,
            base: 50.0,
            pamt: 1.0,
            tone: 8000.0,
            vel: 0.0,
            svf: Svf::default(),
            noise: Noise::new(0x1234_5678),
        }
    }

    pub fn trigger(&mut self, p: &Params, vel: f32, sr: f32) {
        let v = |i| val(SoundEngine::Kick, p, i);
        let decay = v(3) / 1000.0;
        self.base = v(0);
        self.pamt = v(1);
        self.pcoef = decay_coef(v(2) / 1000.0, sr);
        self.amp_coef = decay_coef(decay, sr);
        self.click_amt = v(4);
        self.tone = v(5);
        self.tail = v(6);
        self.tail_coef = decay_coef(decay * 2.5 + 0.2, sr);
        self.phase = 0.0;
        self.amp = 1.0;
        self.penv = 1.0;
        self.click = 1.0;
        self.click_coef = decay_coef(0.0015, sr);
        self.vel = vel;
    }

    pub fn update(&mut self, p: &Params) {
        self.tone = val(SoundEngine::Kick, p, 5);
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if self.amp < SILENT && self.tail < SILENT {
            return 0.0;
        }
        let f = self.base * (1.0 + (self.pamt - 1.0) * self.penv);
        let s = (self.phase * TAU).sin() * (self.amp + self.tail * 0.8)
            + self.noise.next() * self.click * self.click_amt * 0.6;
        self.phase = (self.phase + f / sr).fract();
        self.amp *= self.amp_coef;
        self.tail *= self.tail_coef;
        self.penv *= self.pcoef;
        self.click *= self.click_coef;
        self.svf.process(s, self.tone, 1.0, sr).low * self.vel * 0.85
    }
}

/// Tuned body plus filtered noise.
#[derive(Debug, Clone)]
pub struct Snare {
    phase: f32,
    body: f32,
    body_coef: f32,
    penv: f32,
    pcoef: f32,
    noise_amp: f32,
    noise_coef: f32,
    tune: f32,
    snap: f32,
    body_lvl: f32,
    noise_lvl: f32,
    noise_tone: f32,
    vel: f32,
    svf: Svf,
    noise: Noise,
}

impl Snare {
    pub fn new() -> Self {
        Self {
            phase: 0.0,
            body: 0.0,
            body_coef: 0.0,
            penv: 0.0,
            pcoef: 0.0,
            noise_amp: 0.0,
            noise_coef: 0.0,
            tune: 200.0,
            snap: 0.5,
            body_lvl: 0.5,
            noise_lvl: 0.5,
            noise_tone: 4000.0,
            vel: 0.0,
            svf: Svf::default(),
            noise: Noise::new(0x2545_F491),
        }
    }

    pub fn trigger(&mut self, p: &Params, vel: f32, sr: f32) {
        let v = |i| val(SoundEngine::Snare, p, i);
        self.tune = v(0);
        self.body_coef = decay_coef(v(1) / 1000.0, sr);
        self.body_lvl = v(2);
        self.snap = v(3);
        self.noise_lvl = v(4);
        self.noise_tone = v(5);
        self.noise_coef = decay_coef(v(6) / 1000.0, sr);
        self.pcoef = decay_coef(0.01, sr);
        self.phase = 0.0;
        self.body = 1.0;
        self.penv = 1.0;
        self.noise_amp = 1.0;
        self.vel = vel;
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if self.body < SILENT && self.noise_amp < SILENT {
            return 0.0;
        }
        let f = self.tune * (1.0 + self.snap * 1.5 * self.penv);
        let b = (self.phase * TAU).sin() * self.body * self.body_lvl;
        self.phase = (self.phase + f / sr).fract();
        let o = self.svf.process(self.noise.next(), self.noise_tone, 0.9, sr);
        let n = (o.band * 1.4 + o.high * 0.4) * self.noise_amp * self.noise_lvl;
        self.body *= self.body_coef;
        self.penv *= self.pcoef;
        self.noise_amp *= self.noise_coef;
        (b + n) * self.vel * 0.8
    }
}

/// Band-passed noise bursts and a tail.
#[derive(Debug, Clone)]
pub struct Clap {
    t: u32,
    tone: f32,
    k: f32,
    tail: f32,
    tail_coef: f32,
    snap: f32,
    spread: f32,
    bursts: usize,
    vel: f32,
    active: bool,
    svf: Svf,
    noise: Noise,
}

impl Clap {
    pub fn new() -> Self {
        Self {
            t: 0,
            tone: 1500.0,
            k: 1.2,
            tail: 0.0,
            tail_coef: 0.0,
            snap: 0.5,
            spread: 0.011,
            bursts: 3,
            vel: 0.0,
            active: false,
            svf: Svf::default(),
            noise: Noise::new(0x9E37_79B9),
        }
    }

    pub fn trigger(&mut self, p: &Params, vel: f32, sr: f32) {
        let v = |i| val(SoundEngine::Clap, p, i);
        self.tone = v(0);
        self.k = 0.4 + p[1].clamp(0.0, 1.0) * 1.6;
        self.tail = 1.0;
        self.tail_coef = decay_coef(v(2) / 1000.0, sr);
        self.snap = 0.3 + v(3) * 0.7;
        self.spread = v(4) / 1000.0;
        self.bursts = choice_index(p[5], 5) + 1;
        self.t = 0;
        self.vel = vel;
        self.active = true;
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let ts = self.t as f32 / sr;
        let tail_start = self.spread * (self.bursts - 1) as f32 + 0.002;
        let mut burst = 0.0f32;
        if ts < tail_start + 0.04 {
            for k in 0..self.bursts {
                let d = ts - k as f32 * self.spread;
                if (0.0..0.03).contains(&d) {
                    burst = burst.max((-d / 0.004).exp());
                }
            }
        }
        let tail = if ts >= tail_start {
            let v = self.tail;
            self.tail *= self.tail_coef;
            v
        } else {
            0.0
        };
        let env = burst * self.snap + tail * 0.7;
        let band = self.svf.process(self.noise.next(), self.tone, self.k, sr).band;
        self.t = self.t.saturating_add(1);
        if ts > tail_start + 0.04 && self.tail < SILENT {
            self.active = false;
        }
        band * env * 2.5 * self.vel
    }
}

/// 808-style hat: six square oscillators and noise through a resonant high-pass.
#[derive(Debug, Clone)]
pub struct Hat {
    phases: [f32; 6],
    amp: f32,
    coef: f32,
    att: f32,
    att_inc: f32,
    scale: f32,
    metal: f32,
    bright: f32,
    k: f32,
    vel: f32,
    svf: Svf,
    noise: Noise,
}

const HAT_RATIOS: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

impl Hat {
    pub fn new(seed: u32) -> Self {
        Self {
            phases: [0.0; 6],
            amp: 0.0,
            coef: 0.0,
            att: 1.0,
            att_inc: 1.0,
            scale: 1.0,
            metal: 0.4,
            bright: 7000.0,
            k: 1.0,
            vel: 0.0,
            svf: Svf::default(),
            noise: Noise::new(seed),
        }
    }

    pub fn trigger(&mut self, p: &Params, vel: f32, sr: f32) {
        let v = |i| val(SoundEngine::Hat, p, i);
        self.scale = v(0);
        self.coef = decay_coef(v(1) / 1000.0, sr);
        self.metal = v(2);
        self.bright = v(3);
        self.k = 1.6 - 1.4 * v(4);
        let swell = v(5) / 1000.0;
        self.att_inc = if swell < 0.0005 { 1.0 } else { 1.0 / (swell * sr) };
        self.att = if swell < 0.0005 { 1.0 } else { 0.0 };
        self.amp = 1.0;
        self.vel = vel;
    }

    pub fn update(&mut self, p: &Params) {
        self.bright = val(SoundEngine::Hat, p, 3);
    }

    /// Fade out within a few milliseconds (closed hat cuts the open hat).
    pub fn choke(&mut self, sr: f32) {
        self.coef = decay_coef(0.003, sr);
        self.att = 1.0;
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if self.amp < SILENT {
            return 0.0;
        }
        let mut metal = 0.0;
        for (phase, ratio) in self.phases.iter_mut().zip(HAT_RATIOS) {
            *phase = (*phase + ratio * self.scale / sr).fract();
            metal += if *phase < 0.5 { 1.0 } else { -1.0 };
        }
        metal /= 6.0;
        let src = metal * self.metal + self.noise.next() * (1.0 - self.metal);
        let high = self.svf.process(src, self.bright, self.k, sr).high;
        let out = high * self.amp * self.att * self.vel * 0.8;
        if self.att < 1.0 {
            self.att = (self.att + self.att_inc).min(1.0);
        } else {
            self.amp *= self.coef;
        }
        out
    }
}

/// Two-operator FM percussion with a pitch envelope: toms, congas, blips, bells.
#[derive(Debug, Clone)]
pub struct Perc {
    cphase: f32,
    mphase: f32,
    amp: f32,
    amp_coef: f32,
    penv: f32,
    pcoef: f32,
    ienv: f32,
    icoef: f32,
    nenv: f32,
    ncoef: f32,
    pitch: f32,
    penv_oct: f32,
    ratio: f32,
    index: f32,
    noise_lvl: f32,
    vel: f32,
    noise: Noise,
}

impl Perc {
    pub fn new() -> Self {
        Self {
            cphase: 0.0,
            mphase: 0.0,
            amp: 0.0,
            amp_coef: 0.0,
            penv: 0.0,
            pcoef: 0.0,
            ienv: 0.0,
            icoef: 0.0,
            nenv: 0.0,
            ncoef: 0.0,
            pitch: 200.0,
            penv_oct: 0.0,
            ratio: 1.0,
            index: 0.0,
            noise_lvl: 0.0,
            vel: 0.0,
            noise: Noise::new(0x6C07_8965),
        }
    }

    pub fn trigger(&mut self, p: &Params, vel: f32, note: u8, sr: f32) {
        let v = |i| val(SoundEngine::Perc, p, i);
        self.pitch = v(0) * 2f32.powf((f32::from(note) - 36.0) / 12.0);
        self.penv_oct = v(1);
        self.pcoef = decay_coef(v(2) / 1000.0, sr);
        self.ratio = FM_RATIOS[choice_index(p[3], FM_RATIOS.len())];
        self.index = v(4);
        self.icoef = decay_coef(v(5) / 1000.0, sr);
        self.amp_coef = decay_coef(v(6) / 1000.0, sr);
        self.noise_lvl = v(7);
        self.ncoef = decay_coef(0.02, sr);
        self.cphase = 0.0;
        self.mphase = 0.0;
        self.amp = 1.0;
        self.penv = 1.0;
        self.ienv = 1.0;
        self.nenv = 1.0;
        self.vel = vel;
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if self.amp < SILENT {
            return 0.0;
        }
        let f = (self.pitch * 2f32.powf(self.penv_oct * self.penv)).min(sr * 0.45);
        let m = (self.mphase * TAU).sin() * self.index * self.ienv;
        let c = (self.cphase * TAU + m).sin();
        self.mphase = (self.mphase + f * self.ratio / sr).fract();
        self.cphase = (self.cphase + f / sr).fract();
        let out = (c * self.amp + self.noise.next() * self.nenv * self.noise_lvl) * self.vel * 0.8;
        self.amp *= self.amp_coef;
        self.penv *= self.pcoef;
        self.ienv *= self.icoef;
        self.nenv *= self.ncoef;
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Off,
    Attack,
    Decay,
    Release,
}

/// Subtractive synth: 2 oscillators per note (up to 4-note chords), sub,
/// noise, multimode filter with envelope, ADSR, glide, accent, LFO.
#[derive(Debug, Clone)]
pub struct Synth {
    target: [f32; 4],
    freq: [f32; 4],
    voices: usize,
    ph1: [f32; 4],
    ph2: [f32; 4],
    sub_ph: f32,
    stage: Stage,
    amp: f32,
    gate: u32,
    fenv: f32,
    accent: f32,
    vel: f32,
    lfo_ph: f32,
    wave: usize,
    oct: i32,
    osc2: f32,
    detune: f32,
    sub: f32,
    noise_lvl: f32,
    ftype: usize,
    cutoff: f32,
    k: f32,
    env_oct: f32,
    fenv_coef: f32,
    attack_inc: f32,
    decay_coef: f32,
    sustain: f32,
    release_coef: f32,
    gate_steps: f32,
    glide_coef: f32,
    chord: usize,
    accent_amt: f32,
    lfo_inc: f32,
    lfo_cut: f32,
    vibrato: f32,
    svf: Svf,
    noise: Noise,
}

impl Synth {
    pub fn new() -> Self {
        Self {
            target: [110.0; 4],
            freq: [110.0; 4],
            voices: 1,
            ph1: [0.0; 4],
            ph2: [0.25; 4],
            sub_ph: 0.0,
            stage: Stage::Off,
            amp: 0.0,
            gate: 0,
            fenv: 0.0,
            accent: 0.0,
            vel: 0.0,
            lfo_ph: 0.0,
            wave: 0,
            oct: 0,
            osc2: 0.0,
            detune: 1.0,
            sub: 0.0,
            noise_lvl: 0.0,
            ftype: 0,
            cutoff: 1000.0,
            k: 1.0,
            env_oct: 0.0,
            fenv_coef: 0.0,
            attack_inc: 1.0,
            decay_coef: 0.0,
            sustain: 0.5,
            release_coef: 0.0,
            gate_steps: 0.5,
            glide_coef: 0.0,
            chord: 0,
            accent_amt: 0.0,
            lfo_inc: 0.0,
            lfo_cut: 0.0,
            vibrato: 0.0,
            svf: Svf::default(),
            noise: Noise::new(0x51ED_270B),
        }
    }

    /// Refresh everything that can change while a note sounds.
    pub fn update(&mut self, p: &Params, sr: f32) {
        let v = |i| val(SoundEngine::Synth, p, i);
        self.wave = choice_index(p[synth::WAVE], 5);
        self.oct = choice_index(p[synth::OCTAVE], 5) as i32 - 2;
        self.osc2 = p[synth::OSC2].clamp(0.0, 1.0);
        self.detune = 2f32.powf(v(synth::DETUNE) / 1200.0);
        self.sub = p[synth::SUB].clamp(0.0, 1.0);
        self.noise_lvl = p[synth::NOISE].clamp(0.0, 1.0);
        self.ftype = choice_index(p[synth::FILTER], 3);
        self.cutoff = v(synth::CUTOFF);
        self.k = 2.0 - 1.9 * p[synth::RESONANCE].clamp(0.0, 1.0);
        self.env_oct = v(synth::ENV_AMOUNT);
        self.fenv_coef = decay_coef(v(synth::FILTER_DECAY) / 1000.0, sr);
        self.attack_inc = 1.0 / ((v(synth::ATTACK) / 1000.0).max(0.0005) * sr);
        self.decay_coef = decay_coef(v(synth::DECAY) / 1000.0, sr);
        self.sustain = p[synth::SUSTAIN].clamp(0.0, 1.0);
        self.release_coef = decay_coef(v(synth::RELEASE) / 1000.0, sr);
        self.gate_steps = v(synth::GATE);
        let glide = v(synth::GLIDE) / 1000.0;
        self.glide_coef = if glide < 0.001 { 0.0 } else { (-1.0 / (glide * sr)).exp() };
        self.chord = choice_index(p[synth::CHORD], CHORD_NOTES.len());
        self.accent_amt = p[synth::ACCENT].clamp(0.0, 1.0);
        self.lfo_inc = v(synth::LFO_RATE) / sr;
        self.lfo_cut = p[synth::LFO_CUTOFF].clamp(0.0, 1.0);
        self.vibrato = p[synth::VIBRATO].clamp(0.0, 1.0);
    }

    pub fn trigger(&mut self, p: &Params, vel: f32, note: u8, step_len: f32, sr: f32) {
        self.update(p, sr);
        let intervals = CHORD_NOTES[self.chord];
        let fresh = self.stage == Stage::Off;
        let old_voices = self.voices;
        self.voices = intervals.len();
        for (i, iv) in intervals.iter().enumerate() {
            let n = i32::from(note) + self.oct * 12 + iv;
            let f = midi_hz(n as f32);
            self.target[i] = f;
            if fresh || self.glide_coef == 0.0 || i >= old_voices {
                self.freq[i] = f;
            }
        }
        self.gate = (self.gate_steps * step_len).max(1.0) as u32;
        self.stage = Stage::Attack;
        self.fenv = 1.0;
        self.vel = vel;
        self.accent = if vel >= 0.86 { self.accent_amt } else { 0.0 };
    }

    #[inline]
    fn osc(wave: usize, p: f32, dt: f32) -> f32 {
        match wave {
            0 => 2.0 * p - 1.0 - poly_blep(p, dt),
            1 => pulse(p, dt, 0.5),
            2 => pulse(p, dt, 0.25),
            3 => 1.0 - 4.0 * (p - 0.5).abs(),
            _ => (p * TAU).sin(),
        }
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        match self.stage {
            Stage::Off => return 0.0,
            Stage::Attack => {
                self.amp += self.attack_inc;
                if self.amp >= 1.0 {
                    self.amp = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.amp = self.sustain + (self.amp - self.sustain) * self.decay_coef,
            Stage::Release => {
                self.amp *= self.release_coef;
                if self.amp < SILENT {
                    self.stage = Stage::Off;
                    self.amp = 0.0;
                    return 0.0;
                }
            }
        }
        if self.stage != Stage::Release {
            if self.gate > 0 {
                self.gate -= 1;
            } else {
                self.stage = Stage::Release;
            }
        }

        let lfo = (self.lfo_ph * TAU).sin();
        self.lfo_ph = (self.lfo_ph + self.lfo_inc).fract();
        let vib = if self.vibrato > 0.0 { 2f32.powf(lfo * self.vibrato / 12.0) } else { 1.0 };

        let mut sig = 0.0;
        for i in 0..self.voices {
            if self.glide_coef > 0.0 {
                self.freq[i] = self.target[i] + (self.freq[i] - self.target[i]) * self.glide_coef;
            } else {
                self.freq[i] = self.target[i];
            }
            let f = self.freq[i] * vib;
            let dt = (f / sr).min(0.45);
            let a = Self::osc(self.wave, self.ph1[i], dt);
            self.ph1[i] = (self.ph1[i] + dt).fract();
            let s = if self.osc2 > 0.001 {
                let dt2 = (f * self.detune / sr).min(0.45);
                let b = Self::osc(self.wave, self.ph2[i], dt2);
                self.ph2[i] = (self.ph2[i] + dt2).fract();
                a * (1.0 - 0.5 * self.osc2) + b * self.osc2 * 0.8
            } else {
                a
            };
            sig += s;
        }
        sig /= (self.voices as f32).sqrt();
        if self.sub > 0.001 {
            sig += (self.sub_ph * TAU).sin() * self.sub * 0.8;
            self.sub_ph = (self.sub_ph + self.freq[0] * 0.5 * vib / sr).fract();
        }
        if self.noise_lvl > 0.001 {
            sig += self.noise.next() * self.noise_lvl * 0.4;
        }

        let env = self.fenv * (1.0 + self.accent);
        let fc = self.cutoff * 2f32.powf(self.env_oct * env + lfo * self.lfo_cut * 3.0);
        let k = (self.k * (1.0 - self.accent * 0.3)).max(0.05);
        let o = self.svf.process(sig, fc, k, sr);
        let filtered = match self.ftype {
            1 => o.band,
            2 => o.high,
            _ => o.low,
        };
        self.fenv *= self.fenv_coef;
        filtered * self.amp * self.vel * (1.0 + self.accent * 0.4) * 0.45
    }
}

#[inline]
fn pulse(p: f32, dt: f32, w: f32) -> f32 {
    let mut v = if p < w { 1.0 } else { -1.0 };
    v += poly_blep(p, dt);
    v -= poly_blep((p + 1.0 - w).fract(), dt);
    v
}

/// One track's sound source: holds every engine so a track can switch engines.
#[derive(Debug, Clone)]
pub struct TrackVoice {
    kick: Kick,
    snare: Snare,
    clap: Clap,
    hat: Hat,
    perc: Perc,
    synth: Synth,
}

impl TrackVoice {
    pub fn new(seed: u32) -> Self {
        Self {
            kick: Kick::new(),
            snare: Snare::new(),
            clap: Clap::new(),
            hat: Hat::new(seed),
            perc: Perc::new(),
            synth: Synth::new(),
        }
    }

    pub fn trigger(&mut self, engine: SoundEngine, p: &Params, vel: f32, note: u8, step_len: f32, sr: f32) {
        match engine {
            SoundEngine::Kick => self.kick.trigger(p, vel, sr),
            SoundEngine::Snare => self.snare.trigger(p, vel, sr),
            SoundEngine::Clap => self.clap.trigger(p, vel, sr),
            SoundEngine::Hat => self.hat.trigger(p, vel, sr),
            SoundEngine::Perc => self.perc.trigger(p, vel, note, sr),
            SoundEngine::Synth => self.synth.trigger(p, vel, note, step_len, sr),
        }
    }

    /// Per-block refresh of parameters that should follow knob moves live.
    pub fn update(&mut self, engine: SoundEngine, p: &Params, sr: f32) {
        match engine {
            SoundEngine::Kick => self.kick.update(p),
            SoundEngine::Hat => self.hat.update(p),
            SoundEngine::Synth => self.synth.update(p, sr),
            _ => {}
        }
    }

    #[inline]
    pub fn next(&mut self, engine: SoundEngine, sr: f32) -> f32 {
        match engine {
            SoundEngine::Kick => self.kick.next(sr),
            SoundEngine::Snare => self.snare.next(sr),
            SoundEngine::Clap => self.clap.next(sr),
            SoundEngine::Hat => self.hat.next(sr),
            SoundEngine::Perc => self.perc.next(sr),
            SoundEngine::Synth => self.synth.next(sr),
        }
    }

    /// Cut a ringing hat (closed hat chokes the open hat).
    pub fn choke(&mut self, sr: f32) {
        self.hat.choke(sr);
    }
}
