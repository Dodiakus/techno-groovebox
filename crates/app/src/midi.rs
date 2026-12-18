//! Connection to the controller: finds the DDJ-200, reconnects after it is
//! unplugged and plugged back in, and passes messages to the UI thread.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};

const CLIENT: &str = "Techno Groovebox";
/// Port names containing this (case-insensitive) are used automatically.
const PORT_MATCH: &str = "ddj";
const SCAN_EVERY: Duration = Duration::from_secs(2);

pub struct ControllerLink {
    ctx: egui::Context,
    input: Option<MidiInputConnection<()>>,
    output: Option<MidiOutputConnection>,
    name: Option<String>,
    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    last_scan: Option<Instant>,
    pub error: Option<String>,
}

impl ControllerLink {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { ctx, input: None, output: None, name: None, tx, rx, last_scan: None, error: None }
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn connected(&self) -> bool {
        self.input.is_some()
    }

    /// Call every frame. Every 2 s: connect if a DDJ is present, or notice it was unplugged.
    pub fn poll(&mut self) {
        if self.last_scan.is_some_and(|t| t.elapsed() < SCAN_EVERY) {
            return;
        }
        self.last_scan = Some(Instant::now());
        let Ok(probe) = MidiInput::new(CLIENT) else { return };
        let names: Vec<String> = probe.ports().iter().filter_map(|p| probe.port_name(p).ok()).collect();
        if let Some(name) = &self.name {
            if !names.iter().any(|n| n == name) {
                self.disconnect();
            }
            return;
        }
        if let Some(name) = names.into_iter().find(|n| n.to_lowercase().contains(PORT_MATCH)) {
            match self.connect(&name) {
                Ok(()) => self.error = None,
                Err(e) => self.error = Some(e),
            }
        }
    }

    fn connect(&mut self, name: &str) -> Result<(), String> {
        let mut input = MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
        input.ignore(Ignore::None);
        let port = input
            .ports()
            .into_iter()
            .find(|p| input.port_name(p).ok().as_deref() == Some(name))
            .ok_or("controller disappeared")?;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let conn = input
            .connect(
                &port,
                "groovebox-in",
                move |_stamp, bytes, _| {
                    let _ = tx.send(bytes.to_vec());
                    ctx.request_repaint();
                },
                (),
            )
            .map_err(|e| format!("can't open {name}: {e}. Close rekordbox / Serato / Mixxx if open."))?;
        self.input = Some(conn);
        self.output = MidiOutput::new(CLIENT).ok().and_then(|out| {
            let ports = out.ports();
            let port = ports
                .iter()
                .find(|p| out.port_name(p).ok().as_deref() == Some(name))
                .or_else(|| {
                    ports.iter().find(|p| out.port_name(p).is_ok_and(|n| n.to_lowercase().contains(PORT_MATCH)))
                })?
                .clone();
            out.connect(&port, "groovebox-out").ok()
        });
        self.name = Some(name.to_string());
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.input = None;
        self.output = None;
        self.name = None;
    }

    /// Messages received since the last call.
    pub fn messages(&self) -> Vec<Vec<u8>> {
        self.rx.try_iter().collect()
    }

    /// Send to the controller (LEDs). Ignored when not connected.
    pub fn send(&mut self, bytes: &[u8]) {
        if let Some(out) = &mut self.output {
            let _ = out.send(bytes);
        }
    }
}
