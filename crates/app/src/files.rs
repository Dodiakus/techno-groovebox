//! Where things are stored, and project / WAV file I/O.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use engine::{MAX_PARAMS, Master, Project, STEPS, SoundEngine, Step, TRACKS, TrackSound};
use serde::{Deserialize, Serialize};

pub const EXTENSION: &str = "techno";
const FORMAT: &str = "techno-groovebox";
/// 1 = first app (5 tracks, 3 knobs per sound); 2 = 8 tracks, sound engines,
/// effects; 3 = each pattern has its own sounds, shared mute / solo.
const VERSION: u32 = 3;

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    format: String,
    version: u32,
    project: Project,
}

/// Version 1 layout, only for reading old files.
#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V1File {
    project: V1Project,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V1Project {
    bpm: f32,
    swing: f32,
    sounds: [V1Sound; 5],
    patterns: [V1Pattern; 2],
    active_pattern: usize,
    master: V1Master,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V1Sound {
    level: f32,
    filter: f32,
    muted: bool,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V1Pattern {
    steps: [[Step; STEPS]; 5],
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V1Master {
    filter: f32,
    drive: f32,
    volume: f32,
    drums: f32,
    bass: f32,
}

/// Old tracks Kick, Clap, Closed hat, Open hat, Bass -> new track slots.
const V1_TRACKS: [usize; 5] = [0, 1, 3, 4, 6];

fn migrate_v1(old: V1Project) -> Project {
    let mut p = Project::empty();
    p.bpm = old.bpm;
    p.swing = old.swing;
    p.active_pattern = old.active_pattern;
    for (i, &t) in V1_TRACKS.iter().enumerate() {
        let s = &old.sounds[i];
        p.mutes[t] = s.muted;
        for pat in 0..2 {
            p.patterns[pat].steps[t] = old.patterns[pat].steps[i];
            p.patterns[pat].sounds[t].level = s.level;
            p.patterns[pat].sounds[t].filter = s.filter;
        }
    }
    p.master.filter = old.master.filter;
    p.master.drive = old.master.drive;
    p.master.volume = old.master.volume;
    p.master.drums = old.master.drums;
    p.master.synths = old.master.bass;
    p
}

/// Version 2 layout: one set of sounds (with mute / solo) for both patterns.
#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V2File {
    project: V2Project,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V2Project {
    bpm: f32,
    swing: f32,
    sounds: [V2Sound; TRACKS],
    patterns: [V2Pattern; 2],
    active_pattern: usize,
    master: Master,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V2Sound {
    engine: SoundEngine,
    params: [f32; MAX_PARAMS],
    level: f32,
    pan: f32,
    drive: f32,
    filter: f32,
    delay: f32,
    reverb: f32,
    muted: bool,
    solo: bool,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct V2Pattern {
    steps: [[Step; STEPS]; TRACKS],
}

/// Version 2 had one set of sounds: both patterns start with a copy of it.
fn migrate_v2(old: V2Project) -> Project {
    let mut p = Project::empty();
    p.bpm = old.bpm;
    p.swing = old.swing;
    p.active_pattern = old.active_pattern;
    p.master = old.master;
    for (t, s) in old.sounds.iter().enumerate() {
        let sound = TrackSound {
            engine: s.engine,
            params: s.params,
            level: s.level,
            pan: s.pan,
            drive: s.drive,
            filter: s.filter,
            delay: s.delay,
            reverb: s.reverb,
        };
        for pat in 0..2 {
            p.patterns[pat].sounds[t] = sound;
            p.patterns[pat].steps[t] = old.patterns[pat].steps[t];
        }
        p.mutes[t] = s.muted;
        p.solos[t] = s.solo;
    }
    p
}

/// %APPDATA%\TechnoGroovebox (settings, controller profile, autosave).
pub fn app_dir() -> PathBuf {
    let dir = dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("TechnoGroovebox");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// The setup made by the first version (DDJ-200 only).
pub fn legacy_profile_path() -> PathBuf {
    app_dir().join("ddj200.toml")
}

/// Setup file for one controller: %APPDATA%\TechnoGroovebox\controllers\<name>.toml
pub fn device_profile_path(device: &str) -> PathBuf {
    let dir = app_dir().join("controllers");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{}.toml", file_safe(device)))
}

/// A device name turned into a safe file name ("MPD218 (2)" -> "MPD218_2").
pub fn file_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if s.is_empty() { "controller".into() } else { s }
}

/// Small app settings kept between runs.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// MIDI input the user picked; None = automatic (first Pioneer DDJ).
    #[serde(default)]
    pub midi_device: Option<String>,
}

impl Settings {
    fn path() -> PathBuf {
        app_dir().join("settings.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), text);
        }
    }
}

pub fn autosave_path() -> PathBuf {
    app_dir().join("autosave.techno")
}

/// Documents\Techno Groovebox: default place for songs and exports.
pub fn songs_dir() -> PathBuf {
    let dir = dirs::document_dir().map(|d| d.join("Techno Groovebox")).unwrap_or_else(app_dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn save_project(path: &Path, project: &Project) -> Result<()> {
    let file = ProjectFile { format: FORMAT.into(), version: VERSION, project: *project };
    let text = serde_json::to_string_pretty(&file)?;
    // Write to a temporary file first so a crash never leaves half a project.
    let tmp = path.with_extension("techno.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("saving {}", path.display()))?;
    Ok(())
}

pub fn load_project(path: &Path) -> Result<Project> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let not_ours = || format!("{} is not a Techno Groovebox project", path.display());
    let value: serde_json::Value = serde_json::from_str(&text).with_context(not_ours)?;
    if value.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        bail!(not_ours());
    }
    let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    let mut project = match version {
        1 => migrate_v1(serde_json::from_value::<V1File>(value).with_context(not_ours)?.project),
        2 => migrate_v2(serde_json::from_value::<V2File>(value).with_context(not_ours)?.project),
        3 => serde_json::from_value::<ProjectFile>(value).with_context(not_ours)?.project,
        v if v > u64::from(VERSION) => bail!("{} was made by a newer version of Techno Groovebox", path.display()),
        _ => bail!(not_ours()),
    };
    project.sanitize();
    Ok(project)
}

/// Render `bars` bars of the selected pattern to a 16-bit 48 kHz stereo WAV.
pub fn export_wav(path: &Path, project: &Project, bars: u32) -> Result<()> {
    let sample_rate = 48_000;
    let samples = engine::render_offline(project, sample_rate as f32, bars);
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).with_context(|| format!("creating {}", path.display()))?;
    for s in samples {
        w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

/// Make sure a chosen path has the right extension.
pub fn with_extension(mut path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case(ext)) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        path.set_file_name(format!("{name}.{ext}"));
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn project_round_trip() {
        let mut p = Project::starter();
        p.bpm = 133.5;
        p.patterns[1].steps[4][3].note = 40;
        let path = temp("song.techno");
        save_project(&path, &p).unwrap();
        assert_eq!(load_project(&path).unwrap(), p);
    }

    #[test]
    fn opens_version_1_files() {
        let step = |on| Step { on, velocity: 100, note: 33 };
        let mut steps = [[step(false); STEPS]; 5];
        steps[4][2] = step(true); // old bass track
        steps[2][1] = step(true); // old closed hat
        let old = V1Project {
            bpm: 131.0,
            swing: 0.6,
            sounds: std::array::from_fn(|i| V1Sound { level: 0.1 * i as f32, filter: 0.0, muted: i == 1 }),
            patterns: [V1Pattern { steps }, V1Pattern { steps: [[step(false); STEPS]; 5] }],
            active_pattern: 1,
            master: V1Master { filter: 0.2, drive: 0.3, volume: 0.7, drums: 0.6, bass: 0.5 },
        };
        let json = serde_json::json!({"format": FORMAT, "version": 1, "project": old});
        let path = temp("old.techno");
        std::fs::write(&path, json.to_string()).unwrap();
        let p = load_project(&path).unwrap();
        assert_eq!(p.bpm, 131.0);
        assert_eq!(p.active_pattern, 1);
        assert!(p.patterns[0].steps[6][2].on, "bass moved to track 7");
        assert!(p.patterns[0].steps[3][1].on, "closed hat moved to track 4");
        assert!(p.mutes[1]);
        assert_eq!(p.master.synths, 0.5);
    }

    #[test]
    fn opens_version_2_files_with_sounds_copied_to_both_patterns() {
        let sound = |engine: SoundEngine, level: f32, muted: bool| V2Sound {
            engine,
            params: engine.defaults(),
            level,
            pan: 0.25,
            drive: 0.0,
            filter: 0.0,
            delay: 0.3,
            reverb: 0.0,
            muted,
            solo: false,
        };
        let mut sounds: [V2Sound; TRACKS] = std::array::from_fn(|_| sound(SoundEngine::Kick, 0.5, false));
        sounds[6] = sound(SoundEngine::Synth, 0.42, true);
        let mut steps = [[Step::default(); STEPS]; TRACKS];
        steps[6][3].on = true;
        let old = V2Project {
            bpm: 133.0,
            swing: 0.55,
            sounds,
            patterns: [V2Pattern { steps }, V2Pattern { steps: [[Step::default(); STEPS]; TRACKS] }],
            active_pattern: 0,
            master: Master::default(),
        };
        let json = serde_json::json!({"format": FORMAT, "version": 2, "project": old});
        let path = temp("v2.techno");
        std::fs::write(&path, json.to_string()).unwrap();
        let p = load_project(&path).unwrap();
        assert_eq!(p.bpm, 133.0);
        for pat in &p.patterns {
            assert_eq!(pat.sounds[6].engine, SoundEngine::Synth);
            assert_eq!(pat.sounds[6].level, 0.42);
            assert_eq!(pat.sounds[0].pan, 0.25);
        }
        assert!(p.mutes[6]);
        assert!(p.patterns[0].steps[6][3].on);
        // Saving writes the new format, which loads back unchanged.
        let path3 = temp("v3.techno");
        save_project(&path3, &p).unwrap();
        assert_eq!(load_project(&path3).unwrap(), p);
    }

    #[test]
    fn device_names_become_safe_file_names() {
        assert_eq!(file_safe("DDJ-200"), "DDJ-200");
        assert_eq!(file_safe("MPD218 (2)"), "MPD218_2");
        assert_eq!(file_safe("Launchpad Mini MK3 [MIDI]"), "Launchpad_Mini_MK3_MIDI");
        assert_eq!(file_safe("???"), "controller");
    }

    #[test]
    fn rejects_other_json() {
        let path = temp("other.techno");
        std::fs::write(&path, r#"{"hello": 1}"#).unwrap();
        assert!(load_project(&path).is_err());
    }

    #[test]
    fn exports_a_wav_of_the_right_length() {
        let p = Project::starter(); // 128 BPM: one bar = 90 000 frames at 48 kHz
        let path = temp("loop.wav");
        export_wav(&path, &p, 1).unwrap();
        let r = hound::WavReader::open(&path).unwrap();
        assert_eq!(r.spec().channels, 2);
        assert_eq!(r.duration(), 90_000);
    }

    #[test]
    fn extensions() {
        assert_eq!(with_extension(PathBuf::from("a/b"), "wav"), PathBuf::from("a/b.wav"));
        assert_eq!(with_extension(PathBuf::from("a/b.WAV"), "wav"), PathBuf::from("a/b.WAV"));
        assert_eq!(with_extension(PathBuf::from("my.track"), "techno"), PathBuf::from("my.track.techno"));
    }
}
