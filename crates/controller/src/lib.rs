//! Controller support shared by the probe and the app:
//!
//! - [`profile`]: the TOML file describing what each physical control sends.
//! - [`specs`]: the DDJ-200 control list and the classifier that turns
//!   captured messages into a profile entry.
//! - [`mapping`]: turns live MIDI into named control events using a profile.

pub mod mapping;
pub mod profile;
pub mod specs;

pub use mapping::{Event, Mapper, led_message};
pub use profile::{Control, Input, Kind, Profile};
pub use specs::{Classified, Encoding, Spec, classify, ddj200_specs, generic_specs};
