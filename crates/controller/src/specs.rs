//! The DDJ-200 control list and the classifier used by guided capture.

use std::collections::BTreeMap;

use midi_io::MidiMessage;
use midi_io::message::{SigKind, Signature};

use crate::profile::{Input, Kind, status_byte};

/// One step of the guided capture.
#[derive(Debug, Clone)]
pub struct Spec {
    pub id: String,
    pub label: String,
    pub how: &'static str,
    pub expected: Kind,
}

pub const PRESS: &str = "Press and release it once.";
pub const TURN: &str = "Turn it slowly all the way left, then all the way right.";
pub const SLIDE: &str = "Move it slowly from one end to the other and back.";

/// Controls of the DDJ-200 (names as printed on the unit / in the Mixxx manual).
/// The last four entries are SHIFT combinations (ids contain "shift_").
pub fn ddj200_specs() -> Vec<Spec> {
    let mut v = Vec::new();
    let mut add = |id: String, label: String, how: &'static str, expected: Kind| {
        v.push(Spec { id, label, how, expected });
    };
    for d in 1..=2 {
        let side = if d == 1 { "left" } else { "right" };
        let deck = format!("Deck {d} ({side})");
        add(format!("deck{d}.play"), format!("{deck} PLAY/PAUSE"), PRESS, Kind::Button);
        add(format!("deck{d}.cue"), format!("{deck} CUE"), PRESS, Kind::Button);
        add(format!("deck{d}.sync"), format!("{deck} BEAT SYNC"), PRESS, Kind::Button);
        add(format!("deck{d}.shift"), format!("{deck} SHIFT"), PRESS, Kind::Button);
        for p in 1..=8 {
            add(format!("deck{d}.pad{p}"), format!("{deck} pad {p}"), PRESS, Kind::Button);
        }
        add(
            format!("deck{d}.jog_touch"),
            format!("{deck} jog wheel: touch the top plate"),
            "Touch the top of the jog wheel without turning it, then let go.",
            Kind::Button,
        );
        add(
            format!("deck{d}.jog_top"),
            format!("{deck} jog wheel: turn while touching the top"),
            "Hold the top plate and turn the wheel back and forth a few times.",
            Kind::Relative,
        );
        add(
            format!("deck{d}.jog_ring"),
            format!("{deck} jog wheel: turn the outer ring"),
            "Turn only the outer edge, without touching the top, back and forth.",
            Kind::Relative,
        );
        add(format!("deck{d}.tempo"), format!("{deck} TEMPO slider"), SLIDE, Kind::Absolute);
    }
    for c in 1..=2 {
        let ch = format!("Channel {c}");
        add(format!("ch{c}.hi"), format!("{ch} HI knob"), TURN, Kind::Absolute);
        add(format!("ch{c}.mid"), format!("{ch} MID knob"), TURN, Kind::Absolute);
        add(format!("ch{c}.low"), format!("{ch} LOW knob"), TURN, Kind::Absolute);
        add(format!("ch{c}.cfx"), format!("{ch} CFX (filter) knob"), TURN, Kind::Absolute);
        add(format!("ch{c}.fader"), format!("{ch} channel fader"), SLIDE, Kind::Absolute);
        add(format!("ch{c}.headphone_cue"), format!("HEADPHONE CUE {c} button"), PRESS, Kind::Button);
    }
    add("mixer.crossfader".into(), "Crossfader".into(), SLIDE, Kind::Absolute);
    add("mixer.master".into(), "MASTER button".into(), PRESS, Kind::Button);
    add("mixer.transition_fx".into(), "Transition FX button".into(), PRESS, Kind::Button);
    for d in 1..=2 {
        let deck = format!("Deck {d}");
        let hold = "Hold SHIFT on the same deck, press and release the button, then let go of SHIFT.";
        add(format!("deck{d}.shift_pad1"), format!("{deck} SHIFT + pad 1"), hold, Kind::Button);
        add(format!("deck{d}.shift_play"), format!("{deck} SHIFT + PLAY/PAUSE"), hold, Kind::Button);
    }
    v
}

/// Setup steps for any other MIDI controller: the same control ids as the
/// DDJ-200 (so the app's actions don't change) with plain role names, most
/// useful first. Every step can be skipped.
pub fn generic_specs() -> Vec<Spec> {
    const ENC: &str = "Turn it a few clicks one way, then the other way.";
    let mut v = Vec::new();
    let mut add = |id: &str, label: String, how: &'static str, expected: Kind| {
        v.push(Spec { id: id.to_string(), label, how, expected });
    };
    for p in 1..=16 {
        let (deck, pad) = if p <= 8 { (1, p) } else { (2, p - 8) };
        add(&format!("deck{deck}.pad{pad}"), format!("Step pad {p}"), PRESS, Kind::Button);
    }
    add("deck1.play", "Play / stop button".into(), PRESS, Kind::Button);
    add("deck1.cue", "Stop button".into(), PRESS, Kind::Button);
    add("deck1.jog_ring", "Encoder or wheel to choose the track".into(), ENC, Kind::Relative);
    add("deck2.jog_ring", "Encoder or wheel to choose a sound knob".into(), ENC, Kind::Relative);
    add("deck2.jog_top", "Encoder or wheel to change the chosen knob".into(), ENC, Kind::Relative);
    add("ch1.hi", "Sound knob 1".into(), TURN, Kind::Absolute);
    add("ch1.mid", "Sound knob 2".into(), TURN, Kind::Absolute);
    add("ch1.low", "Sound knob 3".into(), TURN, Kind::Absolute);
    add("ch1.cfx", "Track filter knob".into(), TURN, Kind::Absolute);
    add("ch2.cfx", "Master filter knob".into(), TURN, Kind::Absolute);
    add("ch2.hi", "Delay amount knob".into(), TURN, Kind::Absolute);
    add("ch2.mid", "Reverb amount knob".into(), TURN, Kind::Absolute);
    add("ch2.low", "Master drive knob".into(), TURN, Kind::Absolute);
    add("ch1.fader", "Drums level fader".into(), SLIDE, Kind::Absolute);
    add("ch2.fader", "Synths level fader".into(), SLIDE, Kind::Absolute);
    add("deck1.tempo", "Tempo fader or knob".into(), SLIDE, Kind::Absolute);
    add("deck2.tempo", "Swing knob".into(), TURN, Kind::Absolute);
    add("mixer.crossfader", "Pattern A / B fader".into(), SLIDE, Kind::Absolute);
    add("ch1.headphone_cue", "Previous track button".into(), PRESS, Kind::Button);
    add("ch2.headphone_cue", "Next track button".into(), PRESS, Kind::Button);
    add("mixer.master", "Switch pattern A / B button".into(), PRESS, Kind::Button);
    add("mixer.transition_fx", "Copy pattern button".into(), PRESS, Kind::Button);
    add("deck2.play", "Mute track button".into(), PRESS, Kind::Button);
    add("deck2.cue", "Live pads on / off button".into(), PRESS, Kind::Button);
    add("deck2.sync", "Clear track button".into(), PRESS, Kind::Button);
    add("deck1.sync", "Tap tempo button".into(), PRESS, Kind::Button);
    add("deck1.shift", "Shift / function button (hold for extra actions)".into(), PRESS, Kind::Button);
    v
}

/// How a relative control (jog wheel, endless encoder) encodes movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// 64 = no motion, 65 = +1, 63 = -1.
    Offset64,
    /// 1 = +1, 127 = -1.
    TwosComplement,
}

impl Encoding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Offset64 => "offset64",
            Self::TwosComplement => "twos",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "offset64" => Some(Self::Offset64),
            "twos" => Some(Self::TwosComplement),
            _ => None,
        }
    }

    /// Steps of movement in one message value.
    pub fn delta(self, value: u16) -> i32 {
        let v = i32::from(value as u8 & 0x7F);
        match self {
            Self::Offset64 => v - 64,
            Self::TwosComplement => {
                if v < 64 { v } else { v - 128 }
            }
        }
    }

    fn note(self) -> &'static str {
        match self {
            Self::Offset64 => "relative, offset-64: value - 64 = steps (65 = +1, 63 = -1)",
            Self::TwosComplement => "relative, two's complement: 1.. = forward, 127.. = backward",
        }
    }
}

pub struct Classified {
    pub kind: Kind,
    pub inputs: Vec<Input>,
    pub encoding: Option<Encoding>,
    pub notes: Vec<String>,
}

/// Classify the messages one control sent. Pure function: unit-tested below.
pub fn classify(msgs: &[MidiMessage], expected: Kind) -> Classified {
    let mut groups: BTreeMap<Signature, Vec<u16>> = BTreeMap::new();
    for m in msgs {
        if let (Some(sig), Some(v)) = (m.signature(), m.value()) {
            groups.entry(sig).or_default().push(v);
        }
    }
    let mut notes = Vec::new();
    let mut encoding = None;
    if groups.is_empty() {
        notes.push("no channel messages (only SysEx/clock?)".into());
        return Classified { kind: Kind::Unknown, inputs: vec![], encoding, notes };
    }

    let mut inputs: Vec<Input> = groups
        .iter()
        .map(|(sig, vals)| Input {
            msg_type: sig.kind.as_str().into(),
            channel: sig.channel,
            number: sig.number,
            status: format!("0x{:02X}", status_byte(*sig)),
            min: *vals.iter().min().unwrap(),
            max: *vals.iter().max().unwrap(),
            count: vals.len() as u32,
            role: None,
        })
        .collect();

    let has = |k: SigKind| groups.keys().any(|s| s.kind == k);
    let note_sigs: Vec<Signature> = groups.keys().filter(|s| s.kind == SigKind::Note).copied().collect();
    let cc_sigs: Vec<Signature> = groups.keys().filter(|s| s.kind == SigKind::Cc).copied().collect();

    // A press that came with some movement (touching a jog wheel nudges it):
    // the note is the button; drop the movement so it can't claim the wheel.
    if expected == Kind::Button && !note_sigs.is_empty() && !cc_sigs.is_empty() {
        let dropped: u32 = inputs.iter().filter(|i| i.msg_type != "note").map(|i| i.count).sum();
        inputs.retain(|i| i.msg_type == "note");
        notes.push(format!("ignored {dropped} movement messages sent while pressing"));
        return Classified { kind: Kind::Button, inputs, encoding: None, notes };
    }

    let kind = if has(SigKind::PitchBend) {
        notes.push("pitch bend = 14-bit position".into());
        Kind::Absolute14
    } else if let Some((msb, lsb)) = find_14bit_pair(&cc_sigs) {
        for input in &mut inputs {
            if input.msg_type == "cc" && input.channel == msb.channel {
                if input.number == msb.number {
                    input.role = Some("msb".into());
                } else if input.number == lsb.number {
                    input.role = Some("lsb".into());
                }
            }
        }
        notes.push(format!(
            "14-bit: CC {} = coarse (MSB), CC {} = fine (LSB)",
            msb.number, lsb.number
        ));
        Kind::Absolute14
    } else if !cc_sigs.is_empty() {
        // The CC that sent the most messages is the main one.
        let main = *cc_sigs.iter().max_by_key(|s| groups[s].len()).unwrap();
        let (kind, enc) = classify_cc(&groups[&main], expected, &mut notes);
        encoding = enc;
        kind
    } else if !note_sigs.is_empty() {
        let vals: Vec<u16> = note_sigs.iter().flat_map(|s| groups[s].iter().copied()).collect();
        if vals.iter().any(|v| *v != 0 && *v != 127) {
            notes.push(format!(
                "note values other than 0/127 seen ({}..{}): velocity-sensitive?",
                vals.iter().min().unwrap(),
                vals.iter().max().unwrap()
            ));
        }
        if note_sigs.len() > 1 {
            notes.push(format!("sends {} different notes", note_sigs.len()));
        }
        Kind::Button
    } else {
        notes.push("only pressure/program messages".into());
        Kind::Unknown
    };

    // A jog wheel often sends a touch note alongside its turn CCs.
    if !note_sigs.is_empty() && kind != Kind::Button {
        for input in &mut inputs {
            if input.msg_type == "note" {
                input.role = Some("touch".into());
            }
        }
        notes.push("also sends a note (likely the touch sensor)".into());
    }
    // A wheel's few stray messages from its neighbouring sensor (ring vs. top).
    if kind == Kind::Relative {
        let main = inputs.iter().filter(|i| i.msg_type == "cc").map(|i| i.count).max().unwrap_or(0);
        let before = inputs.len();
        inputs.retain(|i| i.msg_type != "cc" || i.count.saturating_mul(4) >= main);
        if inputs.len() < before {
            notes.push("ignored a few messages from the wheel's other sensor".into());
        }
    }
    if expected != Kind::Skipped && kind != expected && kind != Kind::Unknown {
        notes.push(format!("expected {}, got {}", expected.as_str(), kind.as_str()));
    }
    Classified { kind, inputs, encoding, notes }
}

/// CC n and CC n+32 on the same channel = MIDI 14-bit MSB/LSB pair.
fn find_14bit_pair(ccs: &[Signature]) -> Option<(Signature, Signature)> {
    ccs.iter().find_map(|msb| {
        (msb.number < 32)
            .then(|| ccs.iter().find(|l| l.channel == msb.channel && l.number == msb.number + 32))
            .flatten()
            .map(|lsb| (*msb, *lsb))
    })
}

fn classify_cc(vals: &[u16], expected: Kind, notes: &mut Vec<String>) -> (Kind, Option<Encoding>) {
    let min = *vals.iter().min().unwrap();
    let max = *vals.iter().max().unwrap();
    let only_on_off = vals.iter().all(|v| *v == 0 || *v == 127);
    let relative = relative_encoding(vals);

    if expected == Kind::Button {
        if only_on_off {
            notes.push("button sends CC (0/127) instead of a note".into());
            return (Kind::Button, None);
        }
        notes.push(format!("got movement ({min}..{max}) but no button press; try this step again"));
        return (Kind::Unknown, None);
    }
    if expected == Kind::Relative {
        if let Some(enc) = relative {
            notes.push(enc.note().into());
            return (Kind::Relative, Some(enc));
        }
        notes.push(format!("values {min}..{max} look like positions, not steps"));
        return (Kind::Absolute, None);
    }
    // An encoder turned both ways in two's complement sends 1s and 127s: a wide
    // range, but never the values in between that a real knob sweep passes.
    if let Some(enc @ Encoding::TwosComplement) = relative.filter(|_| vals.len() >= 8) {
        notes.push(format!("{} (looks like an endless encoder)", enc.note()));
        return (Kind::Relative, Some(enc));
    }
    if max - min >= 64 {
        if max - min < 120 {
            notes.push(format!("partial range {min}..{max}: move it end to end next time"));
        }
        return (Kind::Absolute, None);
    }
    if let Some(enc) = relative.filter(|_| vals.len() >= 8) {
        notes.push(format!("{} (looks like an endless encoder)", enc.note()));
        return (Kind::Relative, Some(enc));
    }
    notes.push(format!("partial range {min}..{max}: move it end to end next time"));
    (Kind::Absolute, None)
}

/// Recognise the two common relative encodings.
fn relative_encoding(vals: &[u16]) -> Option<Encoding> {
    if vals.is_empty() {
        return None;
    }
    if vals.iter().all(|v| (33..=95).contains(v)) && vals.iter().any(|v| *v != 64) {
        return Some(Encoding::Offset64);
    }
    if vals.iter().all(|v| (1..=31).contains(v) || (97..=127).contains(v)) {
        return Some(Encoding::TwosComplement);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(msgs: &[&[u8]]) -> Vec<MidiMessage> {
        msgs.iter().map(|b| MidiMessage::parse(b)).collect()
    }

    #[test]
    fn note_press_release_is_a_button() {
        let c = classify(&parse_all(&[&[0x90, 0x0B, 0x7F], &[0x90, 0x0B, 0x00]]), Kind::Button);
        assert_eq!(c.kind, Kind::Button);
        assert_eq!(c.inputs.len(), 1);
        assert_eq!(c.inputs[0].status, "0x90");
        assert_eq!((c.inputs[0].min, c.inputs[0].max), (0, 127));
        assert!(c.notes.is_empty(), "{:?}", c.notes);
    }

    #[test]
    fn full_sweep_cc_is_absolute() {
        let msgs: Vec<MidiMessage> = (0..=127u8)
            .map(|v| MidiMessage::ControlChange { channel: 1, controller: 7, value: v })
            .collect();
        let c = classify(&msgs, Kind::Absolute);
        assert_eq!(c.kind, Kind::Absolute);
        assert!(c.notes.is_empty(), "{:?}", c.notes);
    }

    #[test]
    fn msb_lsb_pair_is_14_bit() {
        let mut msgs = Vec::new();
        for v in [0u8, 64, 127] {
            msgs.push(MidiMessage::ControlChange { channel: 1, controller: 0x13, value: v });
            msgs.push(MidiMessage::ControlChange { channel: 1, controller: 0x33, value: 5 });
        }
        let c = classify(&msgs, Kind::Absolute);
        assert_eq!(c.kind, Kind::Absolute14);
        let roles: Vec<_> = c.inputs.iter().map(|i| (i.number, i.role.clone())).collect();
        assert!(roles.contains(&(0x13, Some("msb".into()))));
        assert!(roles.contains(&(0x33, Some("lsb".into()))));
        assert!(c.notes.iter().any(|n| n.contains("14-bit")));
    }

    #[test]
    fn jog_offset_64_with_touch_note_is_relative() {
        let mut msgs = vec![MidiMessage::NoteOn { channel: 1, note: 0x36, velocity: 127 }];
        for v in [65u8, 66, 65, 63, 62, 63, 65] {
            msgs.push(MidiMessage::ControlChange { channel: 1, controller: 0x22, value: v });
        }
        msgs.push(MidiMessage::NoteOn { channel: 1, note: 0x36, velocity: 0 });
        let c = classify(&msgs, Kind::Relative);
        assert_eq!(c.kind, Kind::Relative);
        assert_eq!(c.encoding, Some(Encoding::Offset64));
        let touch = c.inputs.iter().find(|i| i.msg_type == "note").unwrap();
        assert_eq!(touch.role.as_deref(), Some("touch"));
    }

    #[test]
    fn twos_complement_jog_is_relative() {
        let msgs: Vec<MidiMessage> = [1u8, 2, 1, 127, 126, 127, 1, 1]
            .iter()
            .map(|v| MidiMessage::ControlChange { channel: 2, controller: 0x21, value: *v })
            .collect();
        let c = classify(&msgs, Kind::Relative);
        assert_eq!(c.kind, Kind::Relative);
        assert_eq!(c.encoding, Some(Encoding::TwosComplement));
        // Same encoder where a knob was expected (other controllers, MIDI learn).
        let c = classify(&msgs, Kind::Absolute);
        assert_eq!(c.kind, Kind::Relative);
        assert_eq!(c.encoding, Some(Encoding::TwosComplement));
    }

    #[test]
    fn encoding_deltas() {
        assert_eq!(Encoding::Offset64.delta(65), 1);
        assert_eq!(Encoding::Offset64.delta(61), -3);
        assert_eq!(Encoding::TwosComplement.delta(2), 2);
        assert_eq!(Encoding::TwosComplement.delta(127), -1);
        assert_eq!(Encoding::parse("twos"), Some(Encoding::TwosComplement));
    }

    #[test]
    fn small_knob_movement_is_flagged() {
        let msgs: Vec<MidiMessage> = (60..=70u8)
            .map(|v| MidiMessage::ControlChange { channel: 1, controller: 7, value: v })
            .collect();
        let c = classify(&msgs, Kind::Absolute);
        assert!(matches!(c.kind, Kind::Absolute | Kind::Relative));
        assert!(!c.notes.is_empty());
    }

    #[test]
    fn cc_button() {
        let msgs = parse_all(&[&[0xB0, 0x40, 0x7F], &[0xB0, 0x40, 0x00]]);
        let c = classify(&msgs, Kind::Button);
        assert_eq!(c.kind, Kind::Button);
        assert!(c.notes.iter().any(|n| n.contains("CC")));
    }

    #[test]
    fn touching_a_jog_keeps_only_the_touch_note() {
        // Real DDJ-200 right jog: touch note plus a few "moved" messages.
        let msgs = parse_all(&[&[0x91, 54, 127], &[0xB1, 33, 65], &[0xB1, 34, 65], &[0x91, 54, 0]]);
        let c = classify(&msgs, Kind::Button);
        assert_eq!(c.kind, Kind::Button);
        assert_eq!(c.inputs.len(), 1);
        assert_eq!((c.inputs[0].msg_type.as_str(), c.inputs[0].number), ("note", 54));
    }

    #[test]
    fn movement_without_a_press_is_unknown() {
        let msgs = parse_all(&[&[0xB0, 35, 63], &[0xB0, 35, 63]]);
        assert_eq!(classify(&msgs, Kind::Button).kind, Kind::Unknown);
    }

    #[test]
    fn wheel_drops_stray_messages_from_the_other_sensor() {
        let mut msgs: Vec<MidiMessage> = (0..4).map(|_| MidiMessage::parse(&[0xB1, 33, 63])).collect();
        msgs.extend((0..100).map(|i| MidiMessage::parse(&[0xB1, 34, if i % 2 == 0 { 63 } else { 65 }])));
        let c = classify(&msgs, Kind::Relative);
        assert_eq!(c.kind, Kind::Relative);
        let ccs: Vec<u8> = c.inputs.iter().filter(|i| i.msg_type == "cc").map(|i| i.number).collect();
        assert_eq!(ccs, vec![34]);
    }

    #[test]
    fn pitch_bend_is_14_bit() {
        let msgs = parse_all(&[&[0xE0, 0x00, 0x00], &[0xE0, 0x7F, 0x7F]]);
        assert_eq!(classify(&msgs, Kind::Absolute).kind, Kind::Absolute14);
    }

    #[test]
    fn nothing_useful_is_unknown() {
        let msgs = parse_all(&[&[0xF8], &[0xF0, 0x01, 0xF7]]);
        assert_eq!(classify(&msgs, Kind::Button).kind, Kind::Unknown);
    }

    #[test]
    fn generic_steps_use_known_control_ids() {
        let ddj: Vec<String> = ddj200_specs().into_iter().map(|s| s.id).collect();
        let generic = generic_specs();
        let mut ids: Vec<&str> = generic.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.iter().all(|id| ddj.iter().any(|d| d == id)), "every generic step maps to an app action");
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len());
        assert_eq!(generic[0].label, "Step pad 1");
        assert_eq!(generic[15].id, "deck2.pad8");
    }

    #[test]
    fn spec_ids_are_unique() {
        let specs = ddj200_specs();
        let mut ids: Vec<_> = specs.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len());
        assert_eq!(before, 51);
    }
}
