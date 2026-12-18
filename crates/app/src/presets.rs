//! Sound presets the user saved ("My presets"), stored as JSON next to the
//! controller setup.

use anyhow::{Context, Result};
use engine::{MAX_PARAMS, SoundEngine};
use serde::{Deserialize, Serialize};

use crate::files;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserPreset {
    pub name: String,
    pub engine: SoundEngine,
    /// Stored as a list so files stay readable if the parameter count grows.
    pub params: Vec<f32>,
}

impl UserPreset {
    pub fn new(name: &str, engine: SoundEngine, params: &[f32; MAX_PARAMS]) -> Self {
        Self { name: name.trim().to_string(), engine, params: params.to_vec() }
    }

    pub fn to_params(&self) -> [f32; MAX_PARAMS] {
        let mut out = self.engine.defaults();
        for (o, v) in out.iter_mut().zip(&self.params) {
            *o = if v.is_finite() { v.clamp(0.0, 1.0) } else { *o };
        }
        out
    }

    pub fn matches(&self, engine: SoundEngine, params: &[f32; MAX_PARAMS]) -> bool {
        let n = engine.params().len();
        self.engine == engine && self.to_params()[..n].iter().zip(&params[..n]).all(|(a, b)| (a - b).abs() < 1e-4)
    }
}

fn path() -> std::path::PathBuf {
    files::app_dir().join("presets.json")
}

pub fn load() -> Vec<UserPreset> {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(list: &[UserPreset]) -> Result<()> {
    let text = serde_json::to_string_pretty(list)?;
    std::fs::write(path(), text).context("saving presets")
}

/// Add or replace (same name and engine) a preset.
pub fn upsert(list: &mut Vec<UserPreset>, preset: UserPreset) {
    match list.iter_mut().find(|p| p.engine == preset.engine && p.name.eq_ignore_ascii_case(&preset.name)) {
        Some(existing) => *existing = preset,
        None => list.push(preset),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_upsert() {
        let mut p = SoundEngine::Synth.defaults();
        p[3] = 0.9;
        let a = UserPreset::new(" My Bass ", SoundEngine::Synth, &p);
        assert_eq!(a.name, "My Bass");
        assert!(a.matches(SoundEngine::Synth, &p));
        assert!(!a.matches(SoundEngine::Kick, &p));
        let mut list = vec![a.clone()];
        let mut b = a.clone();
        b.name = "my bass".into();
        b.params[3] = 0.1;
        upsert(&mut list, b);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].params[3], 0.1);
        let json = serde_json::to_string(&list).unwrap();
        let back: Vec<UserPreset> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, list);
    }

    #[test]
    fn short_or_bad_param_lists_fall_back_to_defaults() {
        let p = UserPreset { name: "x".into(), engine: SoundEngine::Kick, params: vec![f32::NAN, 2.0] };
        let v = p.to_params();
        assert_eq!(v[0], SoundEngine::Kick.defaults()[0]);
        assert_eq!(v[1], 1.0);
        assert_eq!(v[2], SoundEngine::Kick.defaults()[2]);
    }
}
