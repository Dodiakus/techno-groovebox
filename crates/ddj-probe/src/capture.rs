//! `capture`: guided walk through every DDJ-200 control in the terminal.
//! For each one we record what it sends, classify it (button / knob /
//! 14-bit fader / jog) and save the result to a TOML profile after every step.
//! The control list and classifier live in `controller::specs` (shared with the app).

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use anyhow::{Result, bail};
use controller::specs::{Spec, classify, ddj200_specs};
use midi_io::MidiMessage;
use midi_io::message::Signature;

use crate::ports::{RawMsg, open_input, stdin_lines};
use crate::profile::{Control, Kind, Profile};

pub fn run(port: &str, out: &Path, only: Option<&str>, quiet_ms: u64) -> Result<()> {
    let specs: Vec<Spec> =
        ddj200_specs().into_iter().filter(|s| only.is_none_or(|p| s.id.starts_with(p))).collect();
    if specs.is_empty() {
        bail!("no control id starts with '{}'", only.unwrap_or_default());
    }
    let mut profile = if out.exists() { Profile::load(out)? } else { Profile::new("Pioneer DDJ-200") };
    let (_conn, rx, port_name) = open_input(port)?;
    profile.device.input_port = port_name.clone();
    let stdin = stdin_lines();

    println!("Capturing from '{port_name}' into {}.", out.display());
    println!("For each control: do what it says. Enter = skip it, q + Enter = save and quit.");
    println!("Knobs and faders: keep moving until done; it moves on after {quiet_ms} ms of stillness.");

    // Which control first claimed each signature, to catch wrong-control mistakes.
    let mut owner: HashMap<Signature, String> = HashMap::new();
    for c in &profile.controls {
        for i in &c.inputs {
            if let Some(sig) = i.signature() {
                owner.entry(sig).or_insert(c.id.clone());
            }
        }
    }

    for (n, spec) in specs.iter().enumerate() {
        while rx.try_recv().is_ok() {} // drop leftovers from the previous control
        while stdin.try_recv().is_ok() {}
        println!("\n[{}/{}] {}", n + 1, specs.len(), spec.label);
        print!("        {}  ", spec.how);
        std::io::stdout().flush()?;

        // Wait for the first message, or Enter (skip) / q (quit).
        let first = loop {
            if let Ok(line) = stdin.try_recv() {
                if line.eq_ignore_ascii_case("q") {
                    profile.save(out)?;
                    println!("\nSaved {} (stopped early).", out.display());
                    return Ok(());
                }
                break None;
            }
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(m) => break Some(m),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => bail!("MIDI input closed (device unplugged?)"),
            }
        };
        let Some(first) = first else {
            println!("-> skipped");
            profile.upsert(Control::skipped(&spec.id, &spec.label, spec.expected));
            profile.save(out)?;
            continue;
        };

        let msgs = collect_until_quiet(first, &rx, &stdin, spec.expected, quiet_ms);
        let parsed: Vec<MidiMessage> = msgs.iter().map(|m| MidiMessage::parse(&m.bytes)).collect();
        let c = classify(&parsed, spec.expected);

        println!("-> {} ({} messages)", c.kind.as_str(), msgs.len());
        for i in &c.inputs {
            let role = i.role.as_deref().map(|r| format!(" [{r}]")).unwrap_or_default();
            println!(
                "        {} ch{} #{} (status {}, number 0x{:02X}) values {}..{}{role}",
                i.msg_type, i.channel, i.number, i.status, i.number, i.min, i.max
            );
        }
        for note in &c.notes {
            println!("        note: {note}");
        }
        for i in &c.inputs {
            if let Some(sig) = i.signature() {
                match owner.get(&sig) {
                    Some(other) if *other != spec.id => println!(
                        "        WARNING: same message as '{other}'. Wrong control? Redo with --only {}",
                        spec.id
                    ),
                    _ => {
                        owner.insert(sig, spec.id.clone());
                    }
                }
            }
        }

        let led = profile.controls.iter().find(|x| x.id == spec.id).and_then(|x| x.led);
        profile.upsert(Control {
            id: spec.id.clone(),
            label: spec.label.clone(),
            expected: spec.expected,
            kind: c.kind,
            inputs: c.inputs,
            led,
            encoding: c.encoding.map(|e| e.as_str().to_string()),
            notes: c.notes,
        });
        profile.save(out)?;
    }
    println!("\nDone. Profile saved to {}.", out.display());
    println!("Next: `ddj-probe leds --profile {}` to test which buttons can be lit.", out.display());
    Ok(())
}

fn collect_until_quiet(
    first: RawMsg,
    rx: &std::sync::mpsc::Receiver<RawMsg>,
    stdin: &std::sync::mpsc::Receiver<String>,
    expected: Kind,
    quiet_ms: u64,
) -> Vec<RawMsg> {
    let mut last = first.at;
    let mut released = MidiMessage::parse(&first.bytes).is_note_release();
    let mut msgs = vec![first];
    loop {
        if stdin.try_recv().is_ok() {
            break; // Enter finishes this control early
        }
        // Buttons finish soon after release; continuous controls wait longer.
        let quiet = if expected == Kind::Button && released { 300 } else { quiet_ms };
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(m) => {
                last = m.at;
                released |= MidiMessage::parse(&m.bytes).is_note_release();
                msgs.push(m);
            }
            Err(RecvTimeoutError::Timeout) => {
                if last.elapsed() >= Duration::from_millis(quiet) {
                    break;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    msgs
}
