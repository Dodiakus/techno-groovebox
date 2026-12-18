//! MIDI port lookup, input/output connections and a stdin line reader.

use std::io::BufRead;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use anyhow::{Result, anyhow};
use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};

const CLIENT: &str = "ddj-probe";

/// A raw MIDI message and the moment it reached this process.
pub struct RawMsg {
    pub at: Instant,
    pub bytes: Vec<u8>,
}

pub fn list() -> Result<()> {
    let input = MidiInput::new(CLIENT)?;
    let output = MidiOutput::new(CLIENT)?;
    let ins: Vec<String> =
        input.ports().iter().map(|p| input.port_name(p).unwrap_or_else(|_| "?".into())).collect();
    let outs: Vec<String> =
        output.ports().iter().map(|p| output.port_name(p).unwrap_or_else(|_| "?".into())).collect();

    println!("MIDI inputs ({}):", ins.len());
    for (i, n) in ins.iter().enumerate() {
        println!("  {i}: {n}{}", ddj_hint(n));
    }
    println!("MIDI outputs ({}):", outs.len());
    for (i, n) in outs.iter().enumerate() {
        println!("  {i}: {n}{}", ddj_hint(n));
    }
    if !ins.iter().any(|n| n.to_lowercase().contains("ddj")) {
        println!(
            "\nNo DDJ input found. Check the USB cable, and close rekordbox/Serato/Mixxx \
             if one of them is holding the port."
        );
    }
    Ok(())
}

fn ddj_hint(name: &str) -> &'static str {
    if name.to_lowercase().contains("ddj") { "   <- controller" } else { "" }
}

fn pick<P: Clone>(
    ports: &[P],
    name_of: impl Fn(&P) -> Option<String>,
    pattern: &str,
    what: &str,
) -> Result<(P, String)> {
    let pat = pattern.to_lowercase();
    let names: Vec<String> = ports.iter().map(|p| name_of(p).unwrap_or_else(|| "?".into())).collect();
    ports
        .iter()
        .zip(&names)
        .find(|(_, n)| n.to_lowercase().contains(&pat))
        .map(|(p, n)| (p.clone(), n.clone()))
        .ok_or_else(|| {
            let avail = if names.is_empty() { "(none)".to_string() } else { names.join(", ") };
            anyhow!("no MIDI {what} port matching '{pattern}'. Available: {avail}")
        })
}

/// Open the first input port whose name contains `pattern`. Messages arrive
/// on the returned channel; keep the connection alive while reading.
pub fn open_input(pattern: &str) -> Result<(MidiInputConnection<()>, Receiver<RawMsg>, String)> {
    let (tx, rx) = mpsc::channel();
    let (conn, name) = open_input_with(pattern, move |bytes| {
        let _ = tx.send(RawMsg { at: Instant::now(), bytes: bytes.to_vec() });
    })?;
    Ok((conn, rx, name))
}

/// Open the input with a custom callback, run on midir's thread for every message.
pub fn open_input_with<F>(pattern: &str, mut on_msg: F) -> Result<(MidiInputConnection<()>, String)>
where
    F: FnMut(&[u8]) + Send + 'static,
{
    let mut input = MidiInput::new(CLIENT)?;
    input.ignore(Ignore::None);
    let ports = input.ports();
    let (port, name) = pick(&ports, |p| input.port_name(p).ok(), pattern, "input")?;
    let conn = input
        .connect(&port, "ddj-probe-in", move |_stamp, bytes, _| on_msg(bytes), ())
        .map_err(|e| anyhow!("could not open MIDI input '{name}': {e}. {BUSY_HINT}"))?;
    Ok((conn, name))
}

pub fn open_output(pattern: &str) -> Result<(MidiOutputConnection, String)> {
    let output = MidiOutput::new(CLIENT)?;
    let ports = output.ports();
    let (port, name) = pick(&ports, |p| output.port_name(p).ok(), pattern, "output")?;
    let conn = output
        .connect(&port, "ddj-probe-out")
        .map_err(|e| anyhow!("could not open MIDI output '{name}': {e}. {BUSY_HINT}"))?;
    Ok((conn, name))
}

const BUSY_HINT: &str =
    "If rekordbox, Serato, Mixxx or another MIDI app is open, close it and try again";

/// Lines typed on stdin (trimmed). Call once per command. If stdin is closed
/// (not a terminal), the receiver reports Disconnected and callers carry on.
pub fn stdin_lines() -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line.trim().to_string()).is_err() {
                break;
            }
        }
    });
    rx
}
