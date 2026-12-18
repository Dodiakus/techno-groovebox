//! Audio engine for the techno groovebox: a sample-accurate 16-step
//! sequencer, 8 tracks each playing one of six synthesized sound engines,
//! and a stereo mixer with delay and reverb.
//!
//! Real-time rules: [`Engine::process_block`] never allocates, locks or does
//! I/O. The app talks to it with [`Command`]s (all `Copy`, sent through a
//! lock-free queue) and reads [`Status`] atomics back.

pub mod dsp;
pub mod engine;
pub mod project;
pub mod sound;
pub mod voices;

pub use engine::{Command, Engine, SCOPE_LEN, Status, render_offline, step_len_samples};
pub use project::{
    MAX_PARAMS, Master, Pattern, Project, STEPS, Step, TRACKS, TrackKind, TrackSound, note_name,
};
pub use sound::{ParamSpec, Preset, SoundEngine, matching_preset, presets_for};
