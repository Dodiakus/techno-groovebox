//! MIDI building blocks shared by the Phase 0 probe and, later, the app.
//!
//! - [`message`]: parse raw MIDI 1.0 bytes into a typed [`MidiMessage`].
//! - [`ble`]: decode BLE-MIDI packets (the format a Bluetooth LE MIDI device
//!   sends) into plain MIDI messages, for platforms whose OS does not do it.

pub mod ble;
pub mod message;

pub use message::{MidiMessage, data_len};
