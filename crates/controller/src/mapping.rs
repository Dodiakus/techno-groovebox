//! Live mapping: raw MIDI in, named control events out.

use std::collections::HashMap;

use midi_io::MidiMessage;
use midi_io::message::Signature;

use crate::profile::{Kind, Profile};
use crate::specs::Encoding;

/// What a control did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Press,
    Release,
    /// Absolute position 0.0..=1.0 (knob, fader, slider).
    Value(f32),
    /// Relative movement in steps (jog wheel); sign = direction.
    Delta(i32),
    /// Jog wheel touch sensor.
    Touch(bool),
}

#[derive(Debug, Clone, Copy)]
enum Role {
    NoteButton,
    CcButton,
    Abs7,
    Bend14,
    Msb,
    Lsb,
    Relative(Encoding),
    Touch,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    control: usize,
    role: Role,
}

/// Turns MIDI messages into (control id, event) pairs using a profile.
#[derive(Debug, Default)]
pub struct Mapper {
    ids: Vec<String>,
    by_sig: HashMap<Signature, Entry>,
    /// Latest MSB/LSB per control, for 14-bit pairs.
    hi_lo: Vec<(u16, u16)>,
}

impl Mapper {
    pub fn new(profile: &Profile) -> Self {
        let mut m = Self::default();
        for c in &profile.controls {
            if matches!(c.kind, Kind::Skipped | Kind::Unknown) {
                continue;
            }
            let control = m.ids.len();
            m.ids.push(c.id.clone());
            m.hi_lo.push((0, 0));
            let enc = c.encoding.as_deref().and_then(Encoding::parse).unwrap_or(Encoding::Offset64);
            // A button that also captured movement (touching a jog wheel nudges
            // it): trust only its notes, so it can't steal the wheel's messages.
            let notes_only = c.expected == Kind::Button && c.kind != Kind::Button;
            // A wheel that also captured a few messages from its neighbouring
            // sensor (ring vs. top plate): keep only its main message.
            let main_cc = c.inputs.iter().filter(|i| i.msg_type == "cc").map(|i| i.count).max().unwrap_or(0);
            for input in &c.inputs {
                if notes_only && input.msg_type != "note" {
                    continue;
                }
                if c.kind == Kind::Relative && input.msg_type == "cc" && input.count.saturating_mul(4) < main_cc {
                    continue;
                }
                let Some(sig) = input.signature() else { continue };
                let role = match (c.kind, input.msg_type.as_str(), input.role.as_deref()) {
                    (_, "note", Some("touch")) => Role::Touch,
                    (Kind::Button, "note", _) => Role::NoteButton,
                    (Kind::Button, "cc", _) => Role::CcButton,
                    (_, "pitchbend", _) => Role::Bend14,
                    (Kind::Absolute14, "cc", Some("msb")) => Role::Msb,
                    (Kind::Absolute14, "cc", Some("lsb")) => Role::Lsb,
                    (Kind::Absolute | Kind::Absolute14, "cc", _) => Role::Abs7,
                    (Kind::Relative, "cc", _) => Role::Relative(enc),
                    (_, "note", _) => Role::NoteButton,
                    _ => continue,
                };
                // First control to claim a message wins.
                m.by_sig.entry(sig).or_insert(Entry { control, role });
            }
        }
        m
    }

    /// Number of mapped controls.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Map one message. Returns the control id and what happened.
    pub fn handle(&mut self, msg: &MidiMessage) -> Option<(&str, Event)> {
        let sig = msg.signature()?;
        let value = msg.value()?;
        let entry = *self.by_sig.get(&sig)?;
        let event = match entry.role {
            Role::NoteButton => {
                if msg.is_note_press() { Event::Press } else { Event::Release }
            }
            Role::CcButton => {
                if value > 63 { Event::Press } else { Event::Release }
            }
            Role::Touch => Event::Touch(msg.is_note_press()),
            Role::Abs7 => Event::Value(f32::from(value) / 127.0),
            Role::Bend14 => Event::Value(f32::from(value) / 16383.0),
            Role::Msb | Role::Lsb => {
                let hl = &mut self.hi_lo[entry.control];
                if matches!(entry.role, Role::Msb) {
                    hl.0 = value;
                } else {
                    hl.1 = value;
                }
                Event::Value(f32::from((hl.0 << 7) | hl.1) / 16383.0)
            }
            Role::Relative(enc) => Event::Delta(enc.delta(value)),
        };
        Some((self.ids[entry.control].as_str(), event))
    }
}

/// The message that lights (or darkens) a control's LED: its own note sent
/// back with value 127 (or 0). `None` if the control has no note input.
pub fn led_message(profile: &Profile, id: &str, on: bool) -> Option<[u8; 3]> {
    let control = profile.controls.iter().find(|c| c.id == id)?;
    if control.led == Some(false) {
        return None;
    }
    let input = control.inputs.iter().find(|i| i.msg_type == "note" && i.role.is_none())?;
    Some([0x90 | (input.channel.saturating_sub(1) & 0x0F), input.number, if on { 0x7F } else { 0 }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{Control, Input};

    fn input(t: &str, ch: u8, num: u8, role: Option<&str>) -> Input {
        Input {
            msg_type: t.into(),
            channel: ch,
            number: num,
            status: String::new(),
            min: 0,
            max: 127,
            count: 1,
            role: role.map(Into::into),
        }
    }

    fn control(id: &str, kind: Kind, inputs: Vec<Input>, encoding: Option<&str>) -> Control {
        Control {
            id: id.into(),
            label: id.into(),
            expected: kind,
            kind,
            inputs,
            led: None,
            encoding: encoding.map(Into::into),
            notes: vec![],
        }
    }

    fn profile() -> Profile {
        let mut p = Profile::new("test");
        p.controls = vec![
            control("deck1.pad1", Kind::Button, vec![input("note", 8, 0, None)], None),
            control(
                "deck1.tempo",
                Kind::Absolute14,
                vec![input("cc", 1, 0, Some("msb")), input("cc", 1, 32, Some("lsb"))],
                None,
            ),
            control(
                "deck1.jog_top",
                Kind::Relative,
                vec![input("cc", 1, 34, None), input("note", 1, 54, Some("touch"))],
                Some("offset64"),
            ),
            control("ch1.hi", Kind::Absolute, vec![input("cc", 1, 7, None)], None),
            Control::skipped("ch2.hi", "x", Kind::Absolute),
        ];
        p
    }

    #[test]
    fn maps_buttons_knobs_faders_and_jogs() {
        let mut m = Mapper::new(&profile());
        assert_eq!(m.len(), 4);
        let ev = |m: &mut Mapper, b: &[u8]| m.handle(&MidiMessage::parse(b)).map(|(id, e)| (id.to_string(), e));

        assert_eq!(ev(&mut m, &[0x97, 0, 127]), Some(("deck1.pad1".into(), Event::Press)));
        assert_eq!(ev(&mut m, &[0x97, 0, 0]), Some(("deck1.pad1".into(), Event::Release)));
        assert_eq!(ev(&mut m, &[0xB0, 7, 127]), Some(("ch1.hi".into(), Event::Value(1.0))));
        assert_eq!(ev(&mut m, &[0xB0, 34, 66]), Some(("deck1.jog_top".into(), Event::Delta(2))));
        assert_eq!(ev(&mut m, &[0x90, 54, 127]), Some(("deck1.jog_top".into(), Event::Touch(true))));

        // 14-bit: MSB 64, LSB 0 = 8192/16383.
        ev(&mut m, &[0xB0, 0, 64]);
        let (_, e) = m.handle(&MidiMessage::parse(&[0xB0, 32, 0])).unwrap();
        assert_eq!(e, Event::Value(8192.0 / 16383.0));

        // Unmapped message.
        assert_eq!(ev(&mut m, &[0x95, 99, 127]), None);
    }

    /// Profile captured from a real DDJ-200 whose jog-touch steps also picked
    /// up wheel movement (the bug that made the right jog do nothing).
    fn captured() -> Profile {
        toml::from_str(include_str!("../testdata/ddj200-captured.toml")).unwrap()
    }

    #[test]
    fn real_ddj200_capture_maps_both_jog_wheels() {
        let mut m = Mapper::new(&captured());
        let ev = |m: &mut Mapper, b: &[u8]| m.handle(&MidiMessage::parse(b)).map(|(id, e)| (id.to_string(), e));
        // Right jog: outer ring = CC 33, top plate = CC 34, touch sensor = note 54 (channel 2).
        assert_eq!(ev(&mut m, &[0xB1, 33, 65]), Some(("deck2.jog_ring".into(), Event::Delta(1))));
        assert_eq!(ev(&mut m, &[0xB1, 34, 63]), Some(("deck2.jog_top".into(), Event::Delta(-1))));
        let (id, e) = ev(&mut m, &[0x91, 54, 127]).unwrap();
        assert!(id.starts_with("deck2.jog"), "{id}");
        assert_eq!(e, Event::Touch(true));
        assert_eq!(ev(&mut m, &[0x91, 54, 0]).unwrap().1, Event::Touch(false));
        // Left jog: ring = CC 33, top plate = CC 35 (channel 1).
        assert_eq!(ev(&mut m, &[0xB0, 33, 63]), Some(("deck1.jog_ring".into(), Event::Delta(-1))));
        assert_eq!(ev(&mut m, &[0xB0, 35, 65]), Some(("deck1.jog_top".into(), Event::Delta(1))));
        // Everything else still maps.
        assert_eq!(ev(&mut m, &[0x97, 2, 127]), Some(("deck1.pad3".into(), Event::Press)));
        assert_eq!(ev(&mut m, &[0x99, 7, 127]), Some(("deck2.pad8".into(), Event::Press)));
        assert_eq!(ev(&mut m, &[0x90, 11, 127]), Some(("deck1.play".into(), Event::Press)));
        assert_eq!(ev(&mut m, &[0xB0, 7, 64]).unwrap().0, "ch1.hi");
        assert_eq!(ev(&mut m, &[0xB6, 31, 0]).unwrap().0, "mixer.crossfader");
    }

    #[test]
    fn led_messages() {
        let p = profile();
        assert_eq!(led_message(&p, "deck1.pad1", true), Some([0x97, 0, 127]));
        assert_eq!(led_message(&p, "deck1.pad1", false), Some([0x97, 0, 0]));
        assert_eq!(led_message(&p, "ch1.hi", true), None);
        assert_eq!(led_message(&p, "missing", true), None);
    }
}
