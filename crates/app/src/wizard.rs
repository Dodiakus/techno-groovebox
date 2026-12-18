//! "Set up controller" screen: learns what every control sends. Pioneer DDJ
//! controllers get the DDJ-200 layout; any other controller gets plain roles
//! ("Step pad 1", "Play / stop button", ...).

use std::time::{Duration, Instant};

use controller::{Control, Kind, Profile, Spec, classify, ddj200_specs, generic_specs};
use midi_io::MidiMessage;

pub struct Wizard {
    specs: Vec<Spec>,
    index: usize,
    pub profile: Profile,
    msgs: Vec<MidiMessage>,
    last_msg: Option<Instant>,
    released: bool,
    ignore_until: Instant,
    pub last_result: Option<String>,
    /// Plain role names for a non-Pioneer controller.
    pub generic: bool,
}

impl Wizard {
    pub fn new(port_name: &str) -> Self {
        let generic = !port_name.to_lowercase().contains("ddj");
        let (specs, name) = if generic {
            (generic_specs(), port_name.to_string())
        } else {
            // SHIFT combinations aren't needed by the app.
            (ddj200_specs().into_iter().filter(|s| !s.id.contains(".shift_")).collect(), format!("Pioneer {port_name}"))
        };
        let mut profile = Profile::new(&name);
        profile.device.input_port = port_name.to_string();
        Self {
            specs,
            generic,
            index: 0,
            profile,
            msgs: Vec::new(),
            last_msg: None,
            released: false,
            ignore_until: Instant::now(),
            last_result: None,
        }
    }

    pub fn current(&self) -> Option<&Spec> {
        self.specs.get(self.index)
    }

    /// (steps done, total)
    pub fn progress(&self) -> (usize, usize) {
        (self.index.min(self.specs.len()), self.specs.len())
    }

    pub fn is_done(&self) -> bool {
        self.index >= self.specs.len()
    }

    /// True while messages for the current control are coming in.
    pub fn is_listening(&self) -> bool {
        !self.msgs.is_empty()
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.feed_at(bytes, Instant::now());
    }

    fn feed_at(&mut self, bytes: &[u8], now: Instant) {
        if self.is_done() || now < self.ignore_until {
            return;
        }
        let m = MidiMessage::parse(bytes);
        if m.signature().is_none() {
            return;
        }
        self.released |= m.is_note_release();
        self.msgs.push(m);
        self.last_msg = Some(now);
    }

    /// Call every frame: finishes the current control after a short silence.
    pub fn tick(&mut self) {
        self.tick_at(Instant::now());
    }

    fn tick_at(&mut self, now: Instant) {
        let (Some(spec), Some(last)) = (self.current(), self.last_msg) else { return };
        let quiet = if spec.expected == Kind::Button && self.released { 300 } else { 1200 };
        if now.saturating_duration_since(last) >= Duration::from_millis(quiet) {
            self.finish_current();
        }
    }

    fn finish_current(&mut self) {
        let spec = self.specs[self.index].clone();
        let c = classify(&self.msgs, spec.expected);
        let detail = c
            .inputs
            .first()
            .map(|i| format!(" ({} ch{} #{})", i.msg_type, i.channel, i.number))
            .unwrap_or_default();
        self.last_result = Some(format!("{}: {}{detail}", spec.label, c.kind.as_str()));
        self.profile.upsert(Control {
            id: spec.id.clone(),
            label: spec.label.clone(),
            expected: spec.expected,
            kind: c.kind,
            inputs: c.inputs,
            led: None,
            encoding: c.encoding.map(|e| e.as_str().to_string()),
            notes: c.notes,
        });
        self.advance();
    }

    /// The controller has no such control (or the user doesn't want it).
    pub fn skip(&mut self) {
        if let Some(spec) = self.current().cloned() {
            self.profile.upsert(Control::skipped(&spec.id, &spec.label, spec.expected));
            self.last_result = Some(format!("{}: skipped", spec.label));
            self.advance();
        }
    }

    pub fn back(&mut self) {
        self.index = self.index.saturating_sub(1);
        self.reset_capture();
    }

    fn advance(&mut self) {
        self.index += 1;
        self.reset_capture();
    }

    fn reset_capture(&mut self) {
        self.msgs.clear();
        self.last_msg = None;
        self.released = false;
        // Ignore stray messages (e.g. a late button release) right after moving on.
        self.ignore_until = Instant::now() + Duration::from_millis(250);
    }

    pub fn mapped_count(&self) -> usize {
        self.profile.controls.iter().filter(|c| !matches!(c.kind, Kind::Skipped | Kind::Unknown)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_a_button_then_skips() {
        let mut w = Wizard::new("DDJ-200");
        assert_eq!(w.current().unwrap().id, "deck1.play");
        let t0 = Instant::now() + Duration::from_secs(1);
        w.feed_at(&[0x90, 0x0B, 0x7F], t0);
        w.feed_at(&[0x90, 0x0B, 0x00], t0 + Duration::from_millis(80));
        assert!(w.is_listening());
        w.tick_at(t0 + Duration::from_millis(200));
        assert_eq!(w.progress().0, 0, "waits for silence");
        w.tick_at(t0 + Duration::from_millis(500));
        assert_eq!(w.progress().0, 1);
        let c = w.profile.controls.iter().find(|c| c.id == "deck1.play").unwrap();
        assert_eq!(c.kind, Kind::Button);

        w.skip();
        assert_eq!(w.progress().0, 2);
        assert_eq!(w.mapped_count(), 1);
        w.back();
        assert_eq!(w.current().unwrap().id, "deck1.cue");
    }

    #[test]
    fn shift_combinations_are_left_out() {
        let w = Wizard::new("DDJ-200");
        assert!(!w.generic);
        assert_eq!(w.progress().1, 47);
    }

    #[test]
    fn other_controllers_get_plain_roles() {
        let mut w = Wizard::new("MPD218");
        assert!(w.generic);
        assert_eq!(w.profile.device.input_port, "MPD218");
        assert_eq!(w.current().unwrap().label, "Step pad 1");
        // A pad sending note 36 becomes step 1.
        let t0 = Instant::now() + Duration::from_secs(1);
        w.feed_at(&[0x99, 36, 100], t0);
        w.feed_at(&[0x89, 36, 0], t0 + Duration::from_millis(60));
        w.tick_at(t0 + Duration::from_millis(500));
        let c = w.profile.controls.iter().find(|c| c.id == "deck1.pad1").unwrap();
        assert_eq!(c.kind, Kind::Button);
        assert_eq!(w.current().unwrap().label, "Step pad 2");
    }
}
