//! Small DSP building blocks. Nothing here allocates after construction.

use std::f32::consts::PI;

/// State-variable filter (topology-preserving transform, after Andrew Simper).
#[derive(Debug, Default, Clone, Copy)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct SvfOut {
    pub low: f32,
    pub band: f32,
    pub high: f32,
}

impl Svf {
    /// `k` = 1/Q: 2.0 is very soft, ~0.1 is very resonant.
    #[inline]
    pub fn process(&mut self, x: f32, cutoff_hz: f32, k: f32, sample_rate: f32) -> SvfOut {
        let fc = cutoff_hz.clamp(10.0, sample_rate * 0.45);
        let g = (PI * fc / sample_rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if !self.ic1.is_finite() || !self.ic2.is_finite() {
            *self = Self::default();
        }
        SvfOut { low: v2, band: v1, high: x - k * v1 - v2 }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// DJ-style filter on one knob: left = low-pass, centre = off, right = high-pass.
#[derive(Debug, Default, Clone, Copy)]
pub struct DjFilter {
    svf: Svf,
}

impl DjFilter {
    #[inline]
    pub fn process(&mut self, x: f32, amount: f32, sample_rate: f32) -> f32 {
        if amount.abs() < 0.02 {
            // Keep the state flowing so turning the knob doesn't click.
            self.svf.process(x, 20_000.0, 1.4, sample_rate);
            return x;
        }
        if amount < 0.0 {
            // -1 -> 20 Hz, 0 -> 20 kHz
            let fc = 20.0 * 1000f32.powf(1.0 + amount);
            self.svf.process(x, fc, 1.2, sample_rate).low
        } else {
            // 0 -> 20 Hz, 1 -> 20 kHz
            let fc = 20.0 * 1000f32.powf(amount);
            self.svf.process(x, fc, 1.2, sample_rate).high
        }
    }
}

/// Fast deterministic white noise in -1..1 (xorshift32).
#[derive(Debug, Clone, Copy)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Transparent below 0.8, then bends smoothly so the output never exceeds 1.0.
#[inline]
pub fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh())
    }
}

/// Band-limited sawtooth correction (polyBLEP).
#[inline]
pub fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// Mono delay line with feedback; the buffer is allocated once in `new`.
#[derive(Debug, Clone)]
pub struct Delay {
    buf: Vec<f32>,
    pos: usize,
}

impl Delay {
    pub fn new(max_samples: usize) -> Self {
        Self { buf: vec![0.0; max_samples.max(1)], pos: 0 }
    }

    /// Returns the delayed (wet) signal and writes input + feedback.
    #[inline]
    pub fn process(&mut self, x: f32, delay_samples: usize, feedback: f32) -> f32 {
        let len = self.buf.len();
        let d = delay_samples.clamp(1, len - 1);
        let read = (self.pos + len - d) % len;
        let wet = self.buf[read];
        let w = x + wet * feedback;
        self.buf[self.pos] = if w.is_finite() { w } else { 0.0 };
        self.pos = (self.pos + 1) % len;
        wet
    }

    pub fn clear(&mut self) {
        self.buf.iter_mut().for_each(|s| *s = 0.0);
    }
}

/// Per-sample multiplier for an exponential decay with time constant `seconds`.
#[inline]
pub fn decay_coef(seconds: f32, sample_rate: f32) -> f32 {
    (-1.0 / (seconds.max(1e-4) * sample_rate)).exp()
}

/// Flush tiny values to zero (denormals make feedback loops slow on x86).
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}

/// Delay line with separate read and write, allocated once.
#[derive(Debug, Clone)]
pub struct DelayLine {
    buf: Vec<f32>,
    pos: usize,
}

impl DelayLine {
    pub fn new(max_samples: usize) -> Self {
        Self { buf: vec![0.0; max_samples.max(2)], pos: 0 }
    }

    #[inline]
    pub fn read(&self, delay: usize) -> f32 {
        let len = self.buf.len();
        self.buf[(self.pos + len - delay.clamp(1, len - 1)) % len]
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.buf[self.pos] = if x.is_finite() { flush(x) } else { 0.0 };
        self.pos = (self.pos + 1) % self.buf.len();
    }
}

/// Stereo ping-pong delay with a low-pass "tone" in the feedback path.
#[derive(Debug, Clone)]
pub struct PingPong {
    l: DelayLine,
    r: DelayLine,
    lp_l: f32,
    lp_r: f32,
}

impl PingPong {
    pub fn new(max_samples: usize) -> Self {
        Self { l: DelayLine::new(max_samples), r: DelayLine::new(max_samples), lp_l: 0.0, lp_r: 0.0 }
    }

    /// `tone` is a one-pole coefficient (0..1, higher = brighter repeats).
    #[inline]
    pub fn process(&mut self, x: f32, delay: usize, feedback: f32, tone: f32) -> (f32, f32) {
        let out_l = self.l.read(delay);
        let out_r = self.r.read(delay);
        self.lp_l = flush(self.lp_l + (out_r - self.lp_l) * tone);
        self.lp_r = flush(self.lp_r + (out_l - self.lp_r) * tone);
        self.l.push(x + self.lp_l * feedback);
        self.r.push(self.lp_r * feedback);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], idx: 0, store: 0.0 }
    }

    #[inline]
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = flush(out * (1.0 - damp) + self.store * damp);
        self.buf[self.idx] = flush(x + self.store * feedback);
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

#[derive(Debug, Clone)]
struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], idx: 0 }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buf[self.idx];
        self.buf[self.idx] = flush(x + b * 0.5);
        self.idx = (self.idx + 1) % self.buf.len();
        b - x
    }
}

/// Stereo reverb after Jezar's Freeverb: 8 combs + 4 all-passes per side.
#[derive(Debug, Clone)]
pub struct Reverb {
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
        const SPREAD: usize = 23;
        let scale = sample_rate / 44_100.0;
        let len = |n: usize, side: usize| ((n + side * SPREAD) as f32 * scale) as usize;
        let side = |s: usize| {
            (
                COMBS.iter().map(|&n| Comb::new(len(n, s))).collect::<Vec<_>>(),
                ALLPASSES.iter().map(|&n| Allpass::new(len(n, s))).collect::<Vec<_>>(),
            )
        };
        let (cl, al) = side(0);
        let (cr, ar) = side(1);
        Self { combs: [cl, cr], allpasses: [al, ar] }
    }

    /// `size` and `damp` are 0..1. Returns the wet stereo signal.
    #[inline]
    pub fn process(&mut self, x: f32, size: f32, damp: f32) -> (f32, f32) {
        let input = x * 0.015;
        let feedback = 0.7 + size.clamp(0.0, 1.0) * 0.28;
        let damp = damp.clamp(0.0, 1.0) * 0.4;
        let mut out = [0.0f32; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let mut acc = 0.0;
            for c in &mut self.combs[side] {
                acc += c.process(input, feedback, damp);
            }
            for a in &mut self.allpasses[side] {
                acc = a.process(acc);
            }
            *o = acc * 3.0;
        }
        (out[0], out[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_never_exceeds_one() {
        for i in -100..=100 {
            let x = i as f32 * 0.1;
            assert!(limit(x).abs() <= 1.0);
        }
        assert_eq!(limit(0.5), 0.5);
    }

    #[test]
    fn noise_is_in_range_and_deterministic() {
        let mut a = Noise::new(1);
        let mut b = Noise::new(1);
        for _ in 0..1000 {
            let x = a.next();
            assert!((-1.0..=1.0).contains(&x));
            assert_eq!(x, b.next());
        }
    }

    #[test]
    fn delay_returns_input_after_delay() {
        let mut d = Delay::new(100);
        let mut out = Vec::new();
        for i in 0..20 {
            out.push(d.process(if i == 0 { 1.0 } else { 0.0 }, 10, 0.0));
        }
        assert_eq!(out[10], 1.0);
        assert_eq!(out.iter().filter(|v| **v != 0.0).count(), 1);
    }

    #[test]
    fn lowpass_passes_dc_and_highpass_blocks_it() {
        let mut lp = Svf::default();
        let mut hp = Svf::default();
        let (mut l, mut h) = (0.0, 0.0);
        for _ in 0..48_000 {
            l = lp.process(1.0, 1000.0, 1.4, 48_000.0).low;
            h = hp.process(1.0, 1000.0, 1.4, 48_000.0).high;
        }
        assert!((l - 1.0).abs() < 1e-3, "{l}");
        assert!(h.abs() < 1e-3, "{h}");
    }
}
