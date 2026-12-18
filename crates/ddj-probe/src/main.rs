//! ddj-probe: Phase 0 hardware test for the Pioneer DDJ-200 (or any MIDI controller).
//!
//! Answers the questions the plan depends on before any app design:
//! what each control sends, whether the host can light the pads, how much
//! delay there is between a pad press and sound, and whether Bluetooth works.

mod ble;
mod capture;
mod click;
mod leds;
mod log;
mod ports;

use std::path::PathBuf;

use controller::profile;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ddj-probe", version, about = "Phase 0 hardware test for the Pioneer DDJ-200")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List MIDI input and output ports.
    Ports,

    /// Print every MIDI message the controller sends (Enter stops).
    Log {
        /// Part of the MIDI port name (case-insensitive).
        #[arg(long, default_value = "DDJ")]
        port: String,
        /// Profile from `capture`, to show control names next to messages.
        #[arg(long)]
        profile: Option<PathBuf>,
        /// Save the session as "<microseconds> <hex bytes>" lines, for replay tests later.
        #[arg(long)]
        record: Option<PathBuf>,
        /// Stop after this many seconds instead of waiting for Enter.
        #[arg(long)]
        seconds: Option<f64>,
    },

    /// Guided walk through every control; writes a TOML controller profile.
    Capture {
        #[arg(long, default_value = "DDJ")]
        port: String,
        /// Profile file to write (merged if it already exists).
        #[arg(long, default_value = "ddj200.toml")]
        out: PathBuf,
        /// Only capture controls whose id starts with this, e.g. "deck1" or "ch2.hi".
        #[arg(long)]
        only: Option<String>,
        /// Silence (ms) that ends a knob/fader/jog capture.
        #[arg(long, default_value_t = 1200)]
        quiet_ms: u64,
    },

    /// Test which LEDs the host can light (asks y/n per button and saves the answers).
    Leds {
        #[arg(long, default_value = "DDJ")]
        port: String,
        #[arg(long, default_value = "ddj200.toml")]
        profile: PathBuf,
        /// Instead of asking per button, light every note number in turn and watch the hardware.
        #[arg(long)]
        sweep: bool,
        /// With --sweep: MIDI channels to sweep, e.g. "1,8". Default: channels seen in the profile, else 1-16.
        #[arg(long, value_delimiter = ',')]
        channels: Vec<u8>,
        /// With --sweep: send Control Change instead of Note On.
        #[arg(long)]
        cc: bool,
        /// With --sweep: milliseconds per step.
        #[arg(long, default_value_t = 150)]
        step_ms: u64,
    },

    /// Metronome plus a sound on every pad press; reports pad-to-sound delay.
    Click {
        #[arg(long, default_value = "DDJ")]
        port: String,
        #[arg(long, default_value_t = 128.0)]
        bpm: f64,
        /// Audio buffer size in frames (default: the driver's choice).
        #[arg(long)]
        buffer: Option<u32>,
        /// Part of the audio output device name (default: system default output).
        #[arg(long)]
        device: Option<String>,
        /// Stop after this many seconds instead of waiting for Enter.
        #[arg(long)]
        seconds: Option<f64>,
        /// Run the audio stream silently (checks the audio path without noise).
        #[arg(long)]
        mute: bool,
        /// Don't open the controller; metronome only.
        #[arg(long)]
        no_midi: bool,
    },

    /// Scan for Bluetooth LE devices and flag BLE-MIDI ones.
    BleScan {
        #[arg(long, default_value_t = 10)]
        seconds: u64,
        /// Show every device found, not only MIDI/DDJ candidates.
        #[arg(long)]
        all: bool,
    },

    /// Connect to a BLE-MIDI device directly and print decoded messages.
    BleListen {
        /// Part of the device's Bluetooth name.
        #[arg(long, default_value = "DDJ")]
        name: String,
        /// Stop after this many seconds instead of waiting for Enter.
        #[arg(long, default_value_t = 120)]
        seconds: u64,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Ports => ports::list(),
        Command::Log { port, profile, record, seconds } => {
            log::run(&port, profile.as_deref(), record.as_deref(), seconds)
        }
        Command::Capture { port, out, only, quiet_ms } => {
            capture::run(&port, &out, only.as_deref(), quiet_ms)
        }
        Command::Leds { port, profile, sweep, channels, cc, step_ms } => {
            if sweep {
                leds::sweep(&port, &profile, &channels, cc, step_ms)
            } else {
                leds::interactive(&port, &profile)
            }
        }
        Command::Click { port, bpm, buffer, device, seconds, mute, no_midi } => click::run(
            click::Options { port, bpm, buffer, device, seconds, mute, no_midi },
        ),
        Command::BleScan { seconds, all } => ble::scan(seconds, all),
        Command::BleListen { name, seconds } => ble::listen(&name, seconds),
    }
}
