//! Connection to the controller: any MIDI input the user picks (or, on
//! "Automatic", the first Pioneer DDJ), reconnecting after it is unplugged
//! and plugged back in, and passing messages to the UI thread.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};

const CLIENT: &str = "Techno Groovebox";
/// On "Automatic", port names containing this (case-insensitive) are used.
const AUTO_MATCH: &str = "ddj";
const SCAN_EVERY: Duration = Duration::from_secs(2);

pub struct ControllerLink {
    ctx: egui::Context,
    input: Option<MidiInputConnection<()>>,
    output: Option<MidiOutputConnection>,
    name: Option<String>,
    /// Exact port name chosen by the user; None = automatic.
    preferred: Option<String>,
    /// MIDI inputs seen at the last scan.
    ports: Vec<String>,
    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    last_scan: Option<Instant>,
    pub error: Option<String>,
}

impl ControllerLink {
    pub fn new(ctx: egui::Context, preferred: Option<String>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            ctx,
            input: None,
            output: None,
            name: None,
            preferred,
            ports: Vec::new(),
            tx,
            rx,
            last_scan: None,
            error: None,
        }
    }

    /// Name of the connected controller.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn connected(&self) -> bool {
        self.input.is_some()
    }

    /// MIDI inputs found at the last scan.
    pub fn ports(&self) -> &[String] {
        &self.ports
    }

    pub fn preferred(&self) -> Option<&str> {
        self.preferred.as_deref()
    }

    /// Choose a device (None = automatic) and reconnect right away.
    pub fn set_preferred(&mut self, port: Option<String>) {
        self.preferred = port;
        self.disconnect();
        self.error = None;
        self.last_scan = None;
    }

    /// Call every frame. Every 2 s: connect to the chosen device, or notice it was unplugged.
    pub fn poll(&mut self) {
        if self.last_scan.is_some_and(|t| t.elapsed() < SCAN_EVERY) {
            return;
        }
        self.last_scan = Some(Instant::now());
        let Ok(probe) = MidiInput::new(CLIENT) else { return };
        let names: Vec<String> = probe.ports().iter().filter_map(|p| probe.port_name(p).ok()).collect();
        self.ports = names.clone();
        if let Some(name) = &self.name {
            if !names.iter().any(|n| n == name) {
                self.disconnect();
            }
            return;
        }
        let target = match &self.preferred {
            Some(p) => names.iter().find(|n| *n == p).cloned(),
            None => names.into_iter().find(|n| n.to_lowercase().contains(AUTO_MATCH)),
        };
        if let Some(name) = target {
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
            .map_err(|e| format!("can't open {name}: {e}. Close other music / DJ apps using it."))?;
        self.input = Some(conn);
        self.output = MidiOutput::new(CLIENT).ok().and_then(|out| {
            let ports = out.ports();
            let lower = name.to_lowercase();
            let names: Vec<String> = ports.iter().map(|p| out.port_name(p).unwrap_or_default()).collect();
            // Same name, else the output whose name contains the input's (or the other way round).
            let i = names.iter().position(|n| n == name).or_else(|| {
                names.iter().position(|n| {
                    let n = n.to_lowercase();
                    !n.is_empty() && (n.contains(&lower) || lower.contains(&n))
                })
            })?;
            out.connect(&ports[i], "groovebox-out").ok()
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

    /// Send to the controller (lights). Ignored when not connected.
    pub fn send(&mut self, bytes: &[u8]) {
        if let Some(out) = &mut self.output {
            let _ = out.send(bytes);
        }
    }
}
