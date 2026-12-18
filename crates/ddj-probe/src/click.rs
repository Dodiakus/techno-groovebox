//! `click`: metronome plus a blip on every pad press, measuring how long a
//! pad press takes to turn into sound inside this program.
//!
//! It also shows the real-time rules the app will follow: the audio callback
//! never allocates, locks or does I/O. The MIDI thread hands pad presses to
//! the audio thread through a lock-free single-producer/single-consumer ring
//! buffer (rtrb); measurements go back the same way.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, StreamConfig};
use midi_io::MidiMessage;

use crate::ports::{open_input_with, stdin_lines};

pub struct Options {
    pub port: String,
    pub bpm: f64,
    pub buffer: Option<u32>,
    pub device: Option<String>,
    pub seconds: Option<f64>,
    pub mute: bool,
    pub no_midi: bool,
}

/// One pad press as measured by the audio thread.
#[derive(Clone, Copy)]
struct Hit {
    /// From the MIDI message reaching this program to the audio callback that played it.
    pickup_us: u32,
    /// The driver's estimate of callback -> sound leaving the device.
    output_us: u32,
}

#[derive(Default)]
struct Stats {
    callbacks: AtomicU64,
    late: AtomicU64,
    max_gap_us: AtomicU64,
    errors: AtomicU64,
    last_frames: AtomicU64,
    output_us_sum: AtomicU64,
}

/// Decaying sine burst.
struct Voice {
    phase: f32,
    freq: f32,
    env: f32,
    decay: f32,
}

impl Voice {
    fn new(sample_rate: f32, decay_ms: f32) -> Self {
        Self { phase: 0.0, freq: 0.0, env: 0.0, decay: (-1.0 / (decay_ms * 0.001 * sample_rate)).exp() }
    }

    fn trigger(&mut self, freq: f32) {
        self.phase = 0.0;
        self.freq = freq;
        self.env = 1.0;
    }

    #[inline]
    fn next(&mut self, sample_rate: f32) -> f32 {
        if self.env < 1e-4 {
            return 0.0;
        }
        let s = (self.phase * std::f32::consts::TAU).sin() * self.env;
        self.phase += self.freq / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        self.env *= self.decay;
        s
    }
}

/// Everything the audio callback owns. Built before the stream starts so the
/// callback itself never allocates.
struct Engine {
    sample_rate: f32,
    channels: usize,
    gain: f32,
    frames_per_beat: f64,
    next_beat: f64,
    frame: u64,
    beat: u64,
    click: Voice,
    pad: Voice,
    presses: rtrb::Consumer<Instant>,
    hits: rtrb::Producer<Hit>,
    stats: Arc<Stats>,
    last_callback: Option<Instant>,
}

impl Engine {
    fn process<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], info: &OutputCallbackInfo) {
        let now = Instant::now();
        let frames = data.len() / self.channels.max(1);
        let st = &self.stats;

        if let Some(prev) = self.last_callback {
            let gap_us = now.duration_since(prev).as_micros() as u64;
            st.max_gap_us.fetch_max(gap_us, Relaxed);
            let period_us = (frames as f64 / f64::from(self.sample_rate) * 1e6) as u64;
            if gap_us > period_us * 3 / 2 + 2_000 {
                st.late.fetch_add(1, Relaxed); // possible dropout
            }
        }
        self.last_callback = Some(now);
        st.callbacks.fetch_add(1, Relaxed);
        st.last_frames.store(frames as u64, Relaxed);

        let ts = info.timestamp();
        let output_us = ts.playback.saturating_duration_since(ts.callback).as_micros() as u64;
        st.output_us_sum.fetch_add(output_us, Relaxed);

        // Pad presses start at the first frame of this buffer.
        while let Ok(at) = self.presses.pop() {
            let pickup_us = now.saturating_duration_since(at).as_micros() as u32;
            let _ = self.hits.push(Hit { pickup_us, output_us: output_us as u32 });
            self.pad.trigger(1046.5);
        }

        for frame in data.chunks_mut(self.channels.max(1)) {
            if self.frame as f64 >= self.next_beat {
                let accent = self.beat % 4 == 0;
                self.click.trigger(if accent { 1760.0 } else { 880.0 });
                self.beat += 1;
                self.next_beat += self.frames_per_beat;
            }
            let s = (self.click.next(self.sample_rate) * 0.6 + self.pad.next(self.sample_rate)) * self.gain;
            let v = T::from_sample(s);
            for out in frame.iter_mut() {
                *out = v;
            }
            self.frame += 1;
        }
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut engine: Engine,
    stats: Arc<Stats>,
) -> Result<cpal::Stream> {
    let stream = device.build_output_stream::<T, _, _>(
        config,
        move |data: &mut [T], info: &OutputCallbackInfo| engine.process(data, info),
        move |e| {
            stats.errors.fetch_add(1, Relaxed);
            eprintln!("audio stream error: {e}");
        },
        None,
    )?;
    Ok(stream)
}

pub fn run(opts: Options) -> Result<()> {
    if !(20.0..=400.0).contains(&opts.bpm) {
        bail!("--bpm must be between 20 and 400");
    }
    let host = cpal::default_host();
    let device = match &opts.device {
        Some(pat) => {
            let pat_l = pat.to_lowercase();
            host.output_devices()?
                .find(|d| d.description().is_ok_and(|x| x.name().to_lowercase().contains(&pat_l)))
                .ok_or_else(|| anyhow!("no audio output device matching '{pat}'"))?
        }
        None => host.default_output_device().ok_or_else(|| anyhow!("no default audio output device"))?,
    };
    let device_name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into());
    let supported = device.default_output_config().context("reading the output device's format")?;
    let sample_format = supported.sample_format();
    let mut config: StreamConfig = supported.config();
    if let Some(b) = opts.buffer {
        config.buffer_size = BufferSize::Fixed(b);
    }
    let sample_rate = config.sample_rate as f32;
    let channels = usize::from(config.channels);

    let (mut press_tx, press_rx) = rtrb::RingBuffer::<Instant>::new(256);
    let (hit_tx, mut hit_rx) = rtrb::RingBuffer::<Hit>::new(1024);
    let stats = Arc::new(Stats::default());

    let _midi = if opts.no_midi {
        None
    } else {
        match open_input_with(&opts.port, move |bytes| {
            if MidiMessage::parse(bytes).is_note_press() {
                let _ = press_tx.push(Instant::now());
            }
        }) {
            Ok((conn, name)) => {
                println!("Controller: '{name}'. Every button/pad press plays a high blip.");
                Some(conn)
            }
            Err(e) => {
                println!("No controller ({e:#}). Metronome only.");
                None
            }
        }
    };

    let engine = Engine {
        sample_rate,
        channels,
        gain: if opts.mute { 0.0 } else { 0.25 },
        frames_per_beat: f64::from(sample_rate) * 60.0 / opts.bpm,
        next_beat: 0.0,
        frame: 0,
        beat: 0,
        click: Voice::new(sample_rate, 15.0),
        pad: Voice::new(sample_rate, 40.0),
        presses: press_rx,
        hits: hit_tx,
        stats: stats.clone(),
        last_callback: None,
    };
    let st = stats.clone();
    let stream = match sample_format {
        SampleFormat::F32 => build::<f32>(&device, config.clone(), engine, st),
        SampleFormat::I16 => build::<i16>(&device, config.clone(), engine, st),
        SampleFormat::I32 => build::<i32>(&device, config.clone(), engine, st),
        SampleFormat::U16 => build::<u16>(&device, config.clone(), engine, st),
        other => bail!("unsupported sample format {other:?}"),
    }
    .with_context(|| match opts.buffer {
        Some(b) => format!(
            "opening '{device_name}' with a {b}-frame buffer. Windows shared-mode audio picks its \
             own buffer size; try without --buffer"
        ),
        None => format!("opening '{device_name}'"),
    })?;
    stream.play().context("starting audio")?;

    let reported = stream.buffer_size().ok();
    println!(
        "Audio: {} / '{device_name}', {} Hz, {} ch, {sample_format:?}, buffer {}",
        host.id().name(),
        config.sample_rate,
        config.channels,
        match (opts.buffer, reported) {
            (_, Some(f)) => format!("{f} frames ({:.1} ms)", f64::from(f) / f64::from(sample_rate) * 1000.0),
            (Some(b), None) => format!("{b} frames requested"),
            (None, None) => "chosen by the driver".into(),
        }
    );
    println!(
        "Metronome at {} BPM{}. Hit pads on the controller. Press Enter to stop.",
        opts.bpm,
        if opts.mute { " (muted)" } else { "" }
    );

    let stdin = stdin_lines();
    let start = Instant::now();
    let deadline = opts.seconds.map(|s| start + Duration::from_secs_f64(s));
    let mut hits: Vec<Hit> = Vec::new();
    loop {
        if deadline.is_some_and(|d| Instant::now() >= d) || stdin.try_recv().is_ok() {
            break;
        }
        while let Ok(h) = hit_rx.pop() {
            let total = f64::from(h.pickup_us + h.output_us) / 1000.0;
            println!(
                "  press -> sound ~ {total:5.1} ms  (wait for audio callback {:4.1} ms + output latency {:4.1} ms)",
                f64::from(h.pickup_us) / 1000.0,
                f64::from(h.output_us) / 1000.0
            );
            hits.push(h);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(stream);

    let cbs = stats.callbacks.load(Relaxed);
    let frames = stats.last_frames.load(Relaxed);
    println!("\n--- summary ({:.0} s) ---", start.elapsed().as_secs_f64());
    println!(
        "Audio callbacks: {cbs}, late (possible dropouts): {}, worst gap: {:.1} ms, stream errors: {}",
        stats.late.load(Relaxed),
        stats.max_gap_us.load(Relaxed) as f64 / 1000.0,
        stats.errors.load(Relaxed)
    );
    if cbs > 0 {
        println!(
            "Buffer per callback: {frames} frames ({:.1} ms). Driver-reported output latency: {:.1} ms on average.",
            frames as f64 / f64::from(sample_rate) * 1000.0,
            stats.output_us_sum.load(Relaxed) as f64 / cbs as f64 / 1000.0
        );
    }
    if hits.is_empty() {
        println!("No pad presses measured.");
    } else {
        let totals: Vec<f64> =
            hits.iter().map(|h| f64::from(h.pickup_us + h.output_us) / 1000.0).collect();
        let n = totals.len() as f64;
        let avg = totals.iter().sum::<f64>() / n;
        let min = totals.iter().copied().fold(f64::INFINITY, f64::min);
        let max = totals.iter().copied().fold(0.0, f64::max);
        let sd = (totals.iter().map(|t| (t - avg).powi(2)).sum::<f64>() / n).sqrt();
        println!(
            "Press -> sound over {} presses: min {min:.1} / avg {avg:.1} / max {max:.1} ms, jitter (std dev) {sd:.1} ms",
            totals.len()
        );
        println!(
            "QA target over USB is under 20 ms: {}",
            if max < 20.0 { "met" } else { "NOT met (try a smaller --buffer, or an ASIO driver later)" }
        );
    }
    println!(
        "Not included above: the controller's own USB/Bluetooth delay and the speaker path. \
         For true end-to-end delay, record a pad tap and its sound with a phone (see README)."
    );
    Ok(())
}
