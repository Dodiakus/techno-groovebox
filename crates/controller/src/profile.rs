//! Controller profile: what each physical control sends, saved as TOML.
//! This file format is the seed of the app's data-driven controller mapping.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use midi_io::message::{SigKind, Signature};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Press/release (notes, or CC with only 0/127).
    Button,
    /// Knob or fader, 7-bit.
    Absolute,
    /// Knob or fader with 14-bit resolution (CC MSB/LSB pair or pitch bend).
    Absolute14,
    /// Endless encoder / jog wheel sending steps, not positions.
    Relative,
    /// Messages arrived but did not fit a pattern.
    Unknown,
    /// Not captured (skipped during capture).
    Skipped,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Absolute => "absolute",
            Self::Absolute14 => "absolute14",
            Self::Relative => "relative",
            Self::Unknown => "unknown",
            Self::Skipped => "skipped",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Profile {
    pub device: DeviceInfo,
    #[serde(default, rename = "control")]
    pub controls: Vec<Control>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub name: String,
    #[serde(default)]
    pub input_port: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_port: Option<String>,
    pub captured_with: String,
    /// Send button / pad lights back to the controller. None = on for Pioneer DDJ, off otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lights: Option<bool>,
}

impl DeviceInfo {
    /// Whether to send lights to this controller.
    pub fn lights_on(&self) -> bool {
        self.lights.unwrap_or_else(|| self.input_port.to_lowercase().contains("ddj"))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Control {
    /// Stable id, e.g. "deck1.pad3", "ch2.fader".
    pub id: String,
    pub label: String,
    /// What we expected before capturing.
    pub expected: Kind,
    /// What the captured messages look like.
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "input")]
    pub inputs: Vec<Input>,
    /// Can the host light this control's LED? None = not tested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub led: Option<bool>,
    /// For relative controls: "offset64" or "twos" (see `specs::Encoding`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl Control {
    /// A control that was not captured.
    pub fn skipped(id: &str, label: &str, expected: Kind) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            expected,
            kind: Kind::Skipped,
            inputs: vec![],
            led: None,
            encoding: None,
            notes: vec![],
        }
    }
}

/// One message signature a control sent, with the value range observed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Input {
    /// "note", "cc", "pitchbend", ...
    #[serde(rename = "type")]
    pub msg_type: String,
    /// 1-16
    pub channel: u8,
    pub number: u8,
    /// Status byte as hex, e.g. "0x96" (handy for comparing with Pioneer docs).
    pub status: String,
    pub min: u16,
    pub max: u16,
    pub count: u32,
    /// "msb" / "lsb" for 14-bit pairs, "touch" for an extra note on a jog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

impl Input {
    pub fn signature(&self) -> Option<Signature> {
        let kind = match self.msg_type.as_str() {
            "note" => SigKind::Note,
            "cc" => SigKind::Cc,
            "pitchbend" => SigKind::PitchBend,
            "polypressure" => SigKind::PolyPressure,
            "channelpressure" => SigKind::ChannelPressure,
            "program" => SigKind::ProgramChange,
            _ => return None,
        };
        Some(Signature { kind, channel: self.channel, number: self.number })
    }
}

/// Status byte for a signature (Note On for notes).
pub fn status_byte(sig: Signature) -> u8 {
    let base = match sig.kind {
        SigKind::Note => 0x90,
        SigKind::PolyPressure => 0xA0,
        SigKind::Cc => 0xB0,
        SigKind::ProgramChange => 0xC0,
        SigKind::ChannelPressure => 0xD0,
        SigKind::PitchBend => 0xE0,
    };
    base | (sig.channel.saturating_sub(1) & 0x0F)
}

impl Profile {
    pub fn new(name: &str) -> Self {
        Self {
            device: DeviceInfo {
                name: name.to_string(),
                input_port: String::new(),
                output_port: None,
                captured_with: format!("techno-groovebox {}", env!("CARGO_PKG_VERSION")),
                lights: None,
            },
            controls: Vec::new(),
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading profile {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing profile {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let mut text = String::from(
            "# Controller setup written by Techno Groovebox (or the ddj-probe tool).\n\
             # kind: button | absolute | absolute14 | relative | unknown | skipped\n\n",
        );
        text.push_str(&toml::to_string_pretty(self)?);
        std::fs::write(path, text).with_context(|| format!("writing profile {}", path.display()))
    }

    /// Replace the control with the same id, or append it.
    pub fn upsert(&mut self, control: Control) {
        match self.controls.iter_mut().find(|c| c.id == control.id) {
            Some(existing) => *existing = control,
            None => self.controls.push(control),
        }
    }

    /// Signature -> "label" (with " (LSB)" etc. for secondary inputs).
    pub fn label_map(&self) -> HashMap<Signature, String> {
        let mut map = HashMap::new();
        for c in &self.controls {
            for input in &c.inputs {
                if let Some(sig) = input.signature() {
                    let label = match input.role.as_deref() {
                        Some("lsb") => format!("{} (fine/LSB)", c.label),
                        Some("touch") => format!("{} (touch)", c.label),
                        _ => c.label.clone(),
                    };
                    map.entry(sig).or_insert(label);
                }
            }
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let mut p = Profile::new("Pioneer DDJ-200");
        p.upsert(Control {
            id: "deck1.play".into(),
            label: "Deck 1 PLAY/PAUSE".into(),
            expected: Kind::Button,
            kind: Kind::Button,
            inputs: vec![Input {
                msg_type: "note".into(),
                channel: 1,
                number: 11,
                status: "0x90".into(),
                min: 0,
                max: 127,
                count: 2,
                role: None,
            }],
            led: Some(true),
            encoding: None,
            notes: vec![],
        });
        let text = toml::to_string_pretty(&p).unwrap();
        let back: Profile = toml::from_str(&text).unwrap();
        assert_eq!(back, p);
        assert!(text.contains("[[control]]"), "{text}");
    }

    #[test]
    fn upsert_replaces_by_id() {
        let mut p = Profile::new("x");
        let mk = |kind| Control {
            id: "a".into(),
            label: "A".into(),
            expected: Kind::Button,
            kind,
            inputs: vec![],
            led: None,
            encoding: None,
            notes: vec![],
        };
        p.upsert(mk(Kind::Skipped));
        p.upsert(mk(Kind::Button));
        assert_eq!(p.controls.len(), 1);
        assert_eq!(p.controls[0].kind, Kind::Button);
    }

    #[test]
    fn status_bytes() {
        let sig = Signature { kind: SigKind::Note, channel: 7, number: 0 };
        assert_eq!(status_byte(sig), 0x96);
        let sig = Signature { kind: SigKind::Cc, channel: 1, number: 0 };
        assert_eq!(status_byte(sig), 0xB0);
    }
}
