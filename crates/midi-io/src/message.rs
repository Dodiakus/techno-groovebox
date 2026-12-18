//! Typed MIDI 1.0 messages.

use std::fmt;

/// One parsed MIDI 1.0 message. Channels are 1-16, as printed on hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiMessage {
    NoteOff { channel: u8, note: u8, velocity: u8 },
    NoteOn { channel: u8, note: u8, velocity: u8 },
    PolyPressure { channel: u8, note: u8, pressure: u8 },
    ControlChange { channel: u8, controller: u8, value: u8 },
    ProgramChange { channel: u8, program: u8 },
    ChannelPressure { channel: u8, pressure: u8 },
    /// 14-bit value, 0..=16383, centre 8192.
    PitchBend { channel: u8, value: u16 },
    /// System exclusive; only the length is kept (the raw bytes stay with the caller).
    SysEx { len: usize },
    /// System common or real-time message (0xF1..=0xFF except 0xF0/0xF7).
    System { status: u8 },
    /// Bytes that do not form a valid message.
    Invalid,
}

/// Number of data bytes that follow a status byte, or `None` for SysEx
/// (variable length) and for bytes that are not status bytes.
pub fn data_len(status: u8) -> Option<usize> {
    match status {
        0x80..=0xBF | 0xE0..=0xEF => Some(2),
        0xC0..=0xDF => Some(1),
        0xF1 | 0xF3 => Some(1),
        0xF2 => Some(2),
        0xF4..=0xF6 | 0xF8..=0xFF => Some(0),
        _ => None,
    }
}

impl MidiMessage {
    /// Parse one complete message (status byte first; no running status).
    pub fn parse(bytes: &[u8]) -> Self {
        let Some(&status) = bytes.first() else {
            return Self::Invalid;
        };
        if status == 0xF0 {
            return Self::SysEx { len: bytes.len() };
        }
        let Some(n) = data_len(status) else {
            return Self::Invalid;
        };
        if bytes.len() < 1 + n || bytes[1..=n].iter().any(|b| b & 0x80 != 0) {
            return Self::Invalid;
        }
        let channel = (status & 0x0F) + 1;
        let d1 = bytes.get(1).copied().unwrap_or(0);
        let d2 = bytes.get(2).copied().unwrap_or(0);
        match status & 0xF0 {
            0x80 => Self::NoteOff { channel, note: d1, velocity: d2 },
            0x90 => Self::NoteOn { channel, note: d1, velocity: d2 },
            0xA0 => Self::PolyPressure { channel, note: d1, pressure: d2 },
            0xB0 => Self::ControlChange { channel, controller: d1, value: d2 },
            0xC0 => Self::ProgramChange { channel, program: d1 },
            0xD0 => Self::ChannelPressure { channel, pressure: d1 },
            0xE0 => Self::PitchBend { channel, value: (u16::from(d2) << 7) | u16::from(d1) },
            _ => Self::System { status },
        }
    }

    /// True for a note release: Note Off, or Note On with velocity 0.
    pub fn is_note_release(&self) -> bool {
        matches!(self, Self::NoteOff { .. } | Self::NoteOn { velocity: 0, .. })
    }

    /// True for a note press (Note On with velocity > 0).
    pub fn is_note_press(&self) -> bool {
        matches!(self, Self::NoteOn { velocity: 1.., .. })
    }

    /// Identity of the physical control that most likely sent this message,
    /// ignoring its value: (kind, channel 1-16, number).
    /// Note On and Note Off share the "note" kind so a button's press and
    /// release map to the same control.
    pub fn signature(&self) -> Option<Signature> {
        let (kind, channel, number) = match *self {
            Self::NoteOn { channel, note, .. } | Self::NoteOff { channel, note, .. } => {
                (SigKind::Note, channel, note)
            }
            Self::ControlChange { channel, controller, .. } => (SigKind::Cc, channel, controller),
            Self::PitchBend { channel, .. } => (SigKind::PitchBend, channel, 0),
            Self::PolyPressure { channel, note, .. } => (SigKind::PolyPressure, channel, note),
            Self::ChannelPressure { channel, .. } => (SigKind::ChannelPressure, channel, 0),
            Self::ProgramChange { channel, .. } => (SigKind::ProgramChange, channel, 0),
            _ => return None,
        };
        Some(Signature { kind, channel, number })
    }

    /// The value part of the message (velocity, CC value, 14-bit bend, ...).
    pub fn value(&self) -> Option<u16> {
        match *self {
            Self::NoteOff { .. } => Some(0),
            Self::NoteOn { velocity, .. } => Some(velocity.into()),
            Self::PolyPressure { pressure, .. } | Self::ChannelPressure { pressure, .. } => {
                Some(pressure.into())
            }
            Self::ControlChange { value, .. } => Some(value.into()),
            Self::ProgramChange { program, .. } => Some(program.into()),
            Self::PitchBend { value, .. } => Some(value),
            _ => None,
        }
    }
}

impl fmt::Display for MidiMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::NoteOff { channel, note, velocity } => {
                write!(f, "ch{channel:<2} NoteOff  note {note:>3} vel {velocity:>3}")
            }
            Self::NoteOn { channel, note, velocity } => {
                write!(f, "ch{channel:<2} NoteOn   note {note:>3} vel {velocity:>3}")
            }
            Self::PolyPressure { channel, note, pressure } => {
                write!(f, "ch{channel:<2} PolyAT   note {note:>3} val {pressure:>3}")
            }
            Self::ControlChange { channel, controller, value } => {
                write!(f, "ch{channel:<2} CC       num  {controller:>3} val {value:>3}")
            }
            Self::ProgramChange { channel, program } => {
                write!(f, "ch{channel:<2} Program  {program:>3}")
            }
            Self::ChannelPressure { channel, pressure } => {
                write!(f, "ch{channel:<2} ChanAT   val {pressure:>3}")
            }
            Self::PitchBend { channel, value } => write!(f, "ch{channel:<2} Bend     {value:>5}"),
            Self::SysEx { len } => write!(f, "SysEx ({len} bytes)"),
            Self::System { status } => write!(f, "System 0x{status:02X}"),
            Self::Invalid => write!(f, "(invalid)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SigKind {
    Note,
    Cc,
    PitchBend,
    PolyPressure,
    ChannelPressure,
    ProgramChange,
}

impl SigKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Cc => "cc",
            Self::PitchBend => "pitchbend",
            Self::PolyPressure => "polypressure",
            Self::ChannelPressure => "channelpressure",
            Self::ProgramChange => "program",
        }
    }
}

/// Which physical control a message came from, without its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Signature {
    pub kind: SigKind,
    /// 1-16
    pub channel: u8,
    /// Note or CC number (0 for kinds without one).
    pub number: u8,
}

/// Format bytes as space-separated upper-case hex, e.g. `90 0B 7F`.
pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("{b:02X}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_channel_messages() {
        assert_eq!(
            MidiMessage::parse(&[0x96, 0x0B, 0x7F]),
            MidiMessage::NoteOn { channel: 7, note: 11, velocity: 127 }
        );
        assert_eq!(
            MidiMessage::parse(&[0xB0, 0x13, 0x40]),
            MidiMessage::ControlChange { channel: 1, controller: 0x13, value: 0x40 }
        );
        assert_eq!(
            MidiMessage::parse(&[0xE0, 0x00, 0x40]),
            MidiMessage::PitchBend { channel: 1, value: 8192 }
        );
        assert_eq!(
            MidiMessage::parse(&[0xC2, 0x05]),
            MidiMessage::ProgramChange { channel: 3, program: 5 }
        );
    }

    #[test]
    fn note_on_velocity_zero_is_a_release() {
        let m = MidiMessage::parse(&[0x90, 0x0B, 0x00]);
        assert!(m.is_note_release());
        assert!(!m.is_note_press());
        assert!(MidiMessage::parse(&[0x80, 0x0B, 0x40]).is_note_release());
        assert!(MidiMessage::parse(&[0x90, 0x0B, 0x7F]).is_note_press());
    }

    #[test]
    fn press_and_release_share_a_signature() {
        let on = MidiMessage::parse(&[0x90, 0x0B, 0x7F]).signature();
        let off = MidiMessage::parse(&[0x80, 0x0B, 0x00]).signature();
        assert_eq!(on, off);
        assert_eq!(on.unwrap().kind, SigKind::Note);
    }

    #[test]
    fn rejects_short_or_malformed_messages() {
        assert_eq!(MidiMessage::parse(&[]), MidiMessage::Invalid);
        assert_eq!(MidiMessage::parse(&[0x90, 0x0B]), MidiMessage::Invalid);
        assert_eq!(MidiMessage::parse(&[0x90, 0x8B, 0x7F]), MidiMessage::Invalid);
        assert_eq!(MidiMessage::parse(&[0x0B, 0x7F]), MidiMessage::Invalid);
    }

    #[test]
    fn system_messages() {
        assert_eq!(MidiMessage::parse(&[0xF8]), MidiMessage::System { status: 0xF8 });
        assert_eq!(MidiMessage::parse(&[0xF0, 0x7E, 0xF7]), MidiMessage::SysEx { len: 3 });
        assert_eq!(MidiMessage::parse(&[0xF8]).signature(), None);
    }

    #[test]
    fn hex_formatting() {
        assert_eq!(hex(&[0x90, 0x0B, 0x7F]), "90 0B 7F");
        assert_eq!(hex(&[]), "");
    }
}
