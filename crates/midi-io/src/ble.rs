//! BLE-MIDI packet decoding ("MIDI over Bluetooth Low Energy" 1.0 spec).
//!
//! A BLE-MIDI device sends GATT notifications on one characteristic. Each
//! notification is a packet:
//!
//! ```text
//! header      1 0 t t t t t t      timestamp high 6 bits
//! timestamp   1 t t t t t t t      timestamp low 7 bits, before each message
//! status      1 s s s c c c c      may be omitted (running status)
//! data        0 d d d d d d d
//! ```
//!
//! The 13-bit timestamp counts milliseconds and wraps every 8192 ms.
//! SysEx can span packets: continuation packets carry data bytes right after
//! the header, and the final `F7` is preceded by a timestamp byte.
//!
//! macOS decodes this itself once the device is paired in Audio MIDI Setup,
//! so this decoder is for platforms where we talk GATT directly (Windows
//! through btleplug, until Windows MIDI Services ships a BLE transport).

use crate::message::data_len;

/// BLE-MIDI service UUID `03B80E5A-EDE8-4B33-A751-6CE34EC4C700`.
pub const SERVICE_UUID: u128 = 0x03B8_0E5A_EDE8_4B33_A751_6CE3_4EC4_C700;
/// BLE-MIDI data I/O characteristic UUID `7772E5DB-3868-4112-A1A9-F2669D106BF3`.
pub const CHARACTERISTIC_UUID: u128 = 0x7772_E5DB_3868_4112_A1A9_F266_9D10_6BF3;

/// One MIDI message recovered from a BLE-MIDI packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleMidiEvent {
    /// Sender's 13-bit millisecond timestamp (wraps at 8192).
    pub timestamp_ms: u16,
    /// Complete MIDI message, status byte first (running status expanded).
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Empty,
    /// First byte is not a BLE-MIDI header (`10xxxxxx`).
    BadHeader(u8),
    /// The packet ended in the middle of a message.
    UnexpectedEnd,
    /// Data bytes arrived with no earlier channel status to reuse.
    MissingRunningStatus,
    /// A byte that is not allowed at this position.
    UnexpectedByte(u8),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "empty packet"),
            Self::BadHeader(b) => write!(f, "bad header byte 0x{b:02X}"),
            Self::UnexpectedEnd => write!(f, "packet ended mid-message"),
            Self::MissingRunningStatus => write!(f, "data bytes without a status byte"),
            Self::UnexpectedByte(b) => write!(f, "unexpected byte 0x{b:02X}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Stateful decoder: running status and unfinished SysEx carry across packets.
#[derive(Debug, Default)]
pub struct BleMidiDecoder {
    running_status: Option<u8>,
    sysex: Option<Vec<u8>>,
    last_timestamp: u16,
}

impl BleMidiDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode one packet, calling `emit` for every complete MIDI message.
    /// On error the rest of the packet is dropped; messages before the
    /// error have already been emitted.
    pub fn decode(
        &mut self,
        packet: &[u8],
        mut emit: impl FnMut(BleMidiEvent),
    ) -> Result<(), DecodeError> {
        let (&header, rest) = packet.split_first().ok_or(DecodeError::Empty)?;
        if header & 0xC0 != 0x80 {
            return Err(DecodeError::BadHeader(header));
        }
        let mut ts_high = u16::from(header & 0x3F);
        let mut last_low: Option<u8> = None;
        let mut ts = self.last_timestamp;
        let mut i = 0;

        let result = loop {
            let Some(&b) = rest.get(i) else { break Ok(()) };

            if b & 0x80 == 0 {
                // Data byte with no timestamp in front: SysEx continuation,
                // or another message reusing the running status and timestamp.
                if let Some(buf) = self.sysex.as_mut() {
                    buf.push(b);
                    i += 1;
                    continue;
                }
                match self.emit_running(rest, &mut i, ts, &mut emit) {
                    Ok(()) => continue,
                    Err(e) => break Err(e),
                }
            }

            // Timestamp byte.
            let low = b & 0x7F;
            if last_low.is_some_and(|prev| low < prev) {
                ts_high = (ts_high + 1) & 0x3F; // low 7 bits wrapped inside this packet
            }
            last_low = Some(low);
            ts = (ts_high << 7) | u16::from(low);
            i += 1;

            let Some(&next) = rest.get(i) else { break Err(DecodeError::UnexpectedEnd) };
            if next & 0x80 == 0 {
                if let Some(buf) = self.sysex.as_mut() {
                    buf.push(next); // tolerate a stray timestamp inside SysEx data
                    i += 1;
                    continue;
                }
                match self.emit_running(rest, &mut i, ts, &mut emit) {
                    Ok(()) => continue,
                    Err(e) => break Err(e),
                }
            }

            // Status byte.
            i += 1;
            match next {
                0xF7 => match self.sysex.take() {
                    Some(mut buf) => {
                        buf.push(0xF7);
                        emit(BleMidiEvent { timestamp_ms: ts, bytes: buf });
                    }
                    None => break Err(DecodeError::UnexpectedByte(0xF7)),
                },
                // Real-time: may interleave anything, changes no state.
                0xF8..=0xFF => emit(BleMidiEvent { timestamp_ms: ts, bytes: vec![next] }),
                0xF0 => {
                    self.running_status = None;
                    self.sysex = Some(vec![0xF0]);
                }
                _ => {
                    self.sysex = None; // a new status aborts an unterminated SysEx
                    let n = data_len(next).unwrap_or(0);
                    let data = match take_data(rest, i, n) {
                        Ok(d) => d,
                        Err(e) => break Err(e),
                    };
                    i += n;
                    // System common (F1-F6) cancels running status.
                    self.running_status = (next < 0xF0).then_some(next);
                    let mut bytes = Vec::with_capacity(1 + n);
                    bytes.push(next);
                    bytes.extend_from_slice(data);
                    emit(BleMidiEvent { timestamp_ms: ts, bytes });
                }
            }
        };

        self.last_timestamp = ts;
        result
    }

    /// Convenience wrapper that collects the decoded messages.
    pub fn decode_to_vec(&mut self, packet: &[u8]) -> Result<Vec<BleMidiEvent>, DecodeError> {
        let mut out = Vec::new();
        self.decode(packet, |e| out.push(e))?;
        Ok(out)
    }

    fn emit_running(
        &mut self,
        rest: &[u8],
        i: &mut usize,
        ts: u16,
        emit: &mut impl FnMut(BleMidiEvent),
    ) -> Result<(), DecodeError> {
        let status = self.running_status.ok_or(DecodeError::MissingRunningStatus)?;
        let n = data_len(status).unwrap_or(0);
        let data = take_data(rest, *i, n)?;
        *i += n;
        let mut bytes = Vec::with_capacity(1 + n);
        bytes.push(status);
        bytes.extend_from_slice(data);
        emit(BleMidiEvent { timestamp_ms: ts, bytes });
        Ok(())
    }
}

fn take_data(rest: &[u8], start: usize, n: usize) -> Result<&[u8], DecodeError> {
    let data = rest.get(start..start + n).ok_or(DecodeError::UnexpectedEnd)?;
    if let Some(&bad) = data.iter().find(|b| **b & 0x80 != 0) {
        return Err(DecodeError::UnexpectedByte(bad));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(ts: u16, bytes: &[u8]) -> BleMidiEvent {
        BleMidiEvent { timestamp_ms: ts, bytes: bytes.to_vec() }
    }

    #[test]
    fn single_note_on() {
        let mut d = BleMidiDecoder::new();
        let out = d.decode_to_vec(&[0x80, 0x80, 0x90, 0x3C, 0x7F]).unwrap();
        assert_eq!(out, vec![ev(0, &[0x90, 0x3C, 0x7F])]);
    }

    #[test]
    fn timestamp_combines_header_and_low_bits() {
        let mut d = BleMidiDecoder::new();
        let out = d.decode_to_vec(&[0x81, 0x85, 0xB0, 0x07, 0x40]).unwrap();
        assert_eq!(out, vec![ev((1 << 7) | 5, &[0xB0, 0x07, 0x40])]);
    }

    #[test]
    fn two_messages_with_own_timestamps() {
        let mut d = BleMidiDecoder::new();
        let out = d
            .decode_to_vec(&[0x80, 0x81, 0x90, 0x3C, 0x7F, 0x82, 0xB0, 0x07, 0x40])
            .unwrap();
        assert_eq!(out, vec![ev(1, &[0x90, 0x3C, 0x7F]), ev(2, &[0xB0, 0x07, 0x40])]);
    }

    #[test]
    fn running_status_without_timestamp() {
        let mut d = BleMidiDecoder::new();
        let out = d.decode_to_vec(&[0x80, 0x81, 0x90, 0x3C, 0x7F, 0x3E, 0x7F]).unwrap();
        assert_eq!(out, vec![ev(1, &[0x90, 0x3C, 0x7F]), ev(1, &[0x90, 0x3E, 0x7F])]);
    }

    #[test]
    fn running_status_with_timestamp() {
        let mut d = BleMidiDecoder::new();
        let out = d.decode_to_vec(&[0x80, 0x81, 0x90, 0x3C, 0x7F, 0x82, 0x3E, 0x00]).unwrap();
        assert_eq!(out, vec![ev(1, &[0x90, 0x3C, 0x7F]), ev(2, &[0x90, 0x3E, 0x00])]);
    }

    #[test]
    fn running_status_carries_across_packets() {
        let mut d = BleMidiDecoder::new();
        d.decode_to_vec(&[0x80, 0x81, 0xB0, 0x10, 0x41]).unwrap();
        let out = d.decode_to_vec(&[0x80, 0x85, 0x10, 0x3F]).unwrap();
        assert_eq!(out, vec![ev(5, &[0xB0, 0x10, 0x3F])]);
    }

    #[test]
    fn low_timestamp_wrap_increments_high_bits() {
        let mut d = BleMidiDecoder::new();
        let out = d.decode_to_vec(&[0x80, 0xFF, 0xF8, 0x81, 0xF8]).unwrap();
        assert_eq!(out, vec![ev(127, &[0xF8]), ev(129, &[0xF8])]);
    }

    #[test]
    fn realtime_interleaves_without_breaking_running_status() {
        let mut d = BleMidiDecoder::new();
        let out = d
            .decode_to_vec(&[0x80, 0x81, 0x90, 0x3C, 0x7F, 0x82, 0xF8, 0x83, 0x3E, 0x7F])
            .unwrap();
        assert_eq!(
            out,
            vec![ev(1, &[0x90, 0x3C, 0x7F]), ev(2, &[0xF8]), ev(3, &[0x90, 0x3E, 0x7F])]
        );
    }

    #[test]
    fn sysex_spanning_two_packets() {
        let mut d = BleMidiDecoder::new();
        assert!(d.decode_to_vec(&[0x80, 0x81, 0xF0, 0x01, 0x02]).unwrap().is_empty());
        let out = d.decode_to_vec(&[0x80, 0x03, 0x04, 0x82, 0xF7]).unwrap();
        assert_eq!(out, vec![ev(2, &[0xF0, 0x01, 0x02, 0x03, 0x04, 0xF7])]);
    }

    #[test]
    fn system_common_cancels_running_status() {
        let mut d = BleMidiDecoder::new();
        let err = d.decode_to_vec(&[0x80, 0x81, 0x90, 0x3C, 0x7F, 0x82, 0xF2, 0x00, 0x10, 0x3E, 0x7F]);
        assert_eq!(err, Err(DecodeError::MissingRunningStatus));
    }

    #[test]
    fn rejects_bad_packets() {
        let mut d = BleMidiDecoder::new();
        assert_eq!(d.decode_to_vec(&[]), Err(DecodeError::Empty));
        assert_eq!(d.decode_to_vec(&[0x00, 0x90]), Err(DecodeError::BadHeader(0x00)));
        assert_eq!(d.decode_to_vec(&[0xC0, 0x80]), Err(DecodeError::BadHeader(0xC0)));
        assert_eq!(d.decode_to_vec(&[0x80, 0x81, 0x3C, 0x7F]), Err(DecodeError::MissingRunningStatus));
        assert_eq!(d.decode_to_vec(&[0x80, 0x81, 0x90, 0x3C]), Err(DecodeError::UnexpectedEnd));
        assert_eq!(d.decode_to_vec(&[0x80, 0x81]), Err(DecodeError::UnexpectedEnd));
    }

    #[test]
    fn errors_keep_messages_decoded_before_them() {
        let mut d = BleMidiDecoder::new();
        let mut out = Vec::new();
        let r = d.decode(&[0x80, 0x81, 0x90, 0x3C, 0x7F, 0x82, 0x90, 0x3C], |e| out.push(e));
        assert_eq!(r, Err(DecodeError::UnexpectedEnd));
        assert_eq!(out, vec![ev(1, &[0x90, 0x3C, 0x7F])]);
    }

    #[test]
    fn uuids_match_the_spec_strings() {
        assert_eq!(format!("{SERVICE_UUID:032X}"), "03B80E5AEDE84B33A7516CE34EC4C700");
        assert_eq!(format!("{CHARACTERISTIC_UUID:032X}"), "7772E5DB38684112A1A9F2669D106BF3");
    }
}
