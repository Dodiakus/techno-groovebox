//! `log`: print every incoming MIDI message, optionally recording it for replay.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use midi_io::MidiMessage;
use midi_io::message::{Signature, hex};

use crate::ports::{open_input, stdin_lines};
use crate::profile::Profile;

pub fn run(port: &str, profile: Option<&Path>, record: Option<&Path>, seconds: Option<f64>) -> Result<()> {
    let labels = match profile {
        Some(p) => Profile::load(p)?.label_map(),
        None => Default::default(),
    };
    let (_conn, rx, name) = open_input(port)?;
    let stdin = stdin_lines();

    let mut rec = match record {
        Some(p) => {
            let f = File::create(p).with_context(|| format!("creating {}", p.display()))?;
            let mut w = BufWriter::new(f);
            writeln!(w, "# ddj-probe recording from '{name}'. Columns: microseconds_since_start hex_bytes")?;
            Some(w)
        }
        None => None,
    };

    println!("Listening on '{name}'. Move any control. Press Enter to stop.");
    println!("{:>9}  {:>9}  {:<9}  message", "time", "delta", "bytes");

    let start = Instant::now();
    let deadline = seconds.map(|s| start + Duration::from_secs_f64(s));
    let mut last: Option<Instant> = None;
    let mut count = 0u64;
    let mut seen: BTreeMap<Signature, (u16, u16, u32)> = BTreeMap::new();

    loop {
        if deadline.is_some_and(|d| Instant::now() >= d) || stdin.try_recv().is_ok() {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(m) => {
                count += 1;
                let t = m.at.duration_since(start);
                let dt = last.map(|l| m.at.duration_since(l).as_secs_f64() * 1000.0);
                last = Some(m.at);
                let msg = MidiMessage::parse(&m.bytes);
                let label = msg
                    .signature()
                    .and_then(|s| labels.get(&s))
                    .map(|l| format!("  <- {l}"))
                    .unwrap_or_default();
                let dt = dt.map(|d| format!("+{d:.1}ms")).unwrap_or_default();
                println!(
                    "{:>8.3}s  {:>9}  {:<9}  {msg}{label}",
                    t.as_secs_f64(),
                    dt,
                    hex(&m.bytes)
                );
                if let (Some(sig), Some(v)) = (msg.signature(), msg.value()) {
                    let e = seen.entry(sig).or_insert((v, v, 0));
                    e.0 = e.0.min(v);
                    e.1 = e.1.max(v);
                    e.2 += 1;
                }
                if let Some(w) = rec.as_mut() {
                    writeln!(w, "{} {}", t.as_micros(), hex(&m.bytes))?;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                println!("MIDI input closed (device unplugged?).");
                break;
            }
        }
    }

    if let Some(mut w) = rec {
        w.flush()?;
    }
    println!("\n{count} messages from {} distinct controls/signatures.", seen.len());
    if !seen.is_empty() {
        println!("{:<6} {:>3} {:>4} {:>6}  {:>5}..{:<5} {:>5}  label", "type", "ch", "num", "status", "min", "max", "count");
        for (sig, (min, max, n)) in &seen {
            println!(
                "{:<6} {:>3} {:>4}   0x{:02X}  {:>5}..{:<5} {:>5}  {}",
                sig.kind.as_str(),
                sig.channel,
                sig.number,
                crate::profile::status_byte(*sig),
                min,
                max,
                n,
                labels.get(sig).map(String::as_str).unwrap_or("")
            );
        }
    }
    Ok(())
}
