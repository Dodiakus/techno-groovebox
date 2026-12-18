//! Audio output: runs the engine inside the sound card callback.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use anyhow::{Context, Result, anyhow, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, OutputCallbackInfo, SampleFormat, SizedSample, StreamConfig};
use engine::{Command, Engine, Project, Status};

/// Largest block rendered at once; the callback splits bigger buffers.
const MAX_CHUNK: usize = 4096;

pub struct AudioOut {
    _stream: cpal::Stream,
    tx: rtrb::Producer<Command>,
    pub status: Arc<Status>,
    pub device: String,
    pub sample_rate: u32,
    failed: Arc<AtomicBool>,
    latency_us: Arc<AtomicU64>,
    mute: Arc<AtomicBool>,
}

impl AudioOut {
    /// Silence the speakers while the engine keeps running (meters and scope still move).
    pub fn set_muted(&self, muted: bool) {
        self.mute.store(muted, Relaxed);
    }

    /// Open the default output device and start the engine on it.
    pub fn start(project: Project) -> Result<Self> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| anyhow!("no audio output device found"))?;
        let name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Audio output".into());
        let supported = device.default_output_config().context("reading the audio device format")?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();

        let engine = Engine::new(config.sample_rate as f32, project);
        let status = engine.status();
        let (tx, rx) = rtrb::RingBuffer::<Command>::new(64);
        let failed = Arc::new(AtomicBool::new(false));
        let latency_us = Arc::new(AtomicU64::new(0));
        let mute = Arc::new(AtomicBool::new(false));
        let cb = Callback {
            engine,
            rx,
            channels: usize::from(config.channels).max(1),
            scratch: vec![0.0; MAX_CHUNK * 2],
            latency_us: latency_us.clone(),
            mute: mute.clone(),
        };
        let f = failed.clone();
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, cb, f),
            SampleFormat::I16 => build::<i16>(&device, &config, cb, f),
            SampleFormat::I32 => build::<i32>(&device, &config, cb, f),
            SampleFormat::U16 => build::<u16>(&device, &config, cb, f),
            other => bail!("unsupported audio format {other:?}"),
        }
        .with_context(|| format!("opening '{name}'"))?;
        stream.play().context("starting audio")?;

        Ok(Self { _stream: stream, tx, status, device: name, sample_rate: config.sample_rate, failed, latency_us, mute })
    }

    /// Queue a command for the audio thread. False if the queue is full.
    pub fn send(&mut self, cmd: Command) -> bool {
        self.tx.push(cmd).is_ok()
    }

    /// True once the device reported a fatal error (e.g. unplugged).
    pub fn failed(&self) -> bool {
        self.failed.load(Relaxed)
    }

    /// Output latency reported by the driver, in milliseconds.
    pub fn latency_ms(&self) -> f32 {
        self.latency_us.load(Relaxed) as f32 / 1000.0
    }
}

struct Callback {
    engine: Engine,
    rx: rtrb::Consumer<Command>,
    channels: usize,
    scratch: Vec<f32>,
    latency_us: Arc<AtomicU64>,
    mute: Arc<AtomicBool>,
}

impl Callback {
    /// Real-time: no allocation, no locks.
    fn process<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], info: &OutputCallbackInfo) {
        while let Ok(cmd) = self.rx.pop() {
            self.engine.handle(cmd);
        }
        let ts = info.timestamp();
        self.latency_us.store(ts.playback.saturating_duration_since(ts.callback).as_micros() as u64, Relaxed);

        let ch = self.channels;
        let gain = if self.mute.load(Relaxed) { 0.0 } else { 1.0 };
        for chunk in data.chunks_mut(MAX_CHUNK * ch) {
            let frames = chunk.len() / ch;
            let buf = &mut self.scratch[..frames * 2];
            self.engine.process_block(buf);
            for (i, frame) in chunk.chunks_mut(ch).enumerate() {
                let (l, r) = (buf[2 * i] * gain, buf[2 * i + 1] * gain);
                for (c, s) in frame.iter_mut().enumerate() {
                    *s = T::from_sample(if c % 2 == 0 { l } else { r });
                }
            }
        }
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut cb: Callback,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream> {
    let stream = device.build_output_stream::<T, _, _>(
        config.clone(),
        move |data: &mut [T], info: &OutputCallbackInfo| cb.process(data, info),
        move |e| {
            // A reroute to a new default device keeps the stream alive; anything else stops it.
            if !matches!(e.kind(), cpal::ErrorKind::DeviceChanged) {
                failed.store(true, Relaxed);
            }
        },
        None,
    )?;
    Ok(stream)
}
