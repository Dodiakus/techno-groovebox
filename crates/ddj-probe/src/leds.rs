//! `leds`: can the host light the controller's buttons and pads?
//!
//! Pioneer controllers usually light a button when the host sends back the
//! same message the button sends (Note On, same channel and number, value
//! 127) and turn it off with value 0. `interactive` tests exactly that per
//! captured button and records y/n in the profile; `sweep` tries every
//! number on a channel so LEDs with other numbers can be found by eye.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use anyhow::{Result, bail};
use midir::MidiOutputConnection;

use crate::ports::{open_output, stdin_lines};
use crate::profile::{Kind, Profile};

pub fn interactive(port: &str, profile_path: &Path) -> Result<()> {
    if !profile_path.exists() {
        bail!(
            "{} not found. Run `ddj-probe capture` first, or use `leds --sweep`.",
            profile_path.display()
        );
    }
    let mut profile = Profile::load(profile_path)?;
    let (mut out, name) = open_output(port)?;
    profile.device.output_port = Some(name.clone());
    let stdin = stdin_lines();

    let targets: Vec<usize> = profile
        .controls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind == Kind::Button && c.inputs.iter().any(|i| i.msg_type == "note"))
        .map(|(i, _)| i)
        .collect();
    if targets.is_empty() {
        bail!("no captured note buttons in {}", profile_path.display());
    }
    println!("Sending to '{name}'. For each button: is its light ON now?");
    println!("Answer y or n + Enter. Enter alone = skip, q = save and quit.\n");

    for (n, idx) in targets.iter().enumerate() {
        let (label, status, number) = {
            let c = &profile.controls[*idx];
            let i = c.inputs.iter().find(|i| i.msg_type == "note").unwrap();
            (c.label.clone(), 0x90 | (i.channel - 1), i.number)
        };
        out.send(&[status, number, 0x7F])?;
        print!("[{}/{}] {label} (sent {status:02X} {number:02X} 7F) lit? ", n + 1, targets.len());
        std::io::stdout().flush()?;
        let answer = match stdin.recv() {
            Ok(a) => a.to_lowercase(),
            Err(_) => bail!("this command needs an interactive terminal (stdin closed)"),
        };
        out.send(&[status, number, 0x00])?;
        match answer.as_str() {
            "q" => break,
            "y" | "yes" => profile.controls[*idx].led = Some(true),
            "n" | "no" => profile.controls[*idx].led = Some(false),
            _ => {}
        }
        profile.save(profile_path)?;
    }
    profile.save(profile_path)?;

    let lit = profile.controls.iter().filter(|c| c.led == Some(true)).count();
    let unlit = profile.controls.iter().filter(|c| c.led == Some(false)).count();
    println!("\n{lit} lit, {unlit} did not light. Saved to {}.", profile_path.display());
    if unlit > 0 {
        println!("For the ones that did not light, try `ddj-probe leds --sweep` and watch the unit.");
    }
    Ok(())
}

pub fn sweep(port: &str, profile_path: &Path, channels: &[u8], cc: bool, step_ms: u64) -> Result<()> {
    let channels: Vec<u8> = if !channels.is_empty() {
        channels.to_vec()
    } else if profile_path.exists() {
        let set: BTreeSet<u8> = Profile::load(profile_path)?
            .controls
            .iter()
            .flat_map(|c| c.inputs.iter().map(|i| i.channel))
            .collect();
        if set.is_empty() { (1..=16).collect() } else { set.into_iter().collect() }
    } else {
        (1..=16).collect()
    };
    if let Some(bad) = channels.iter().find(|c| !(1..=16).contains(*c)) {
        bail!("channel {bad} is not 1-16");
    }

    let (mut out, name) = open_output(port)?;
    let stdin = stdin_lines();
    let kind = if cc { "CC" } else { "note" };
    println!(
        "Sweeping {kind} 0-127 on channel(s) {channels:?} via '{name}', {step_ms} ms each. \
         Watch the controller and note which numbers light what. Enter stops."
    );

    'outer: for ch in &channels {
        let status = (if cc { 0xB0 } else { 0x90 }) | (ch - 1);
        for number in 0..=127u8 {
            out.send(&[status, number, 0x7F])?;
            print!("\r  ch {ch:>2}  {kind} {number:>3}  ({status:02X} {number:02X} 7F)   ");
            std::io::stdout().flush()?;
            let step = Duration::from_millis(step_ms);
            let stop = match stdin.recv_timeout(step) {
                Ok(_) => true,
                Err(RecvTimeoutError::Timeout) => false,
                // stdin closed (not a terminal): recv returns at once, so still wait.
                Err(RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(step);
                    false
                }
            };
            out.send(&[status, number, 0x00])?;
            if stop {
                println!("\nStopped at ch {ch} {kind} {number}.");
                break 'outer;
            }
        }
    }
    all_off(&mut out, &channels, cc)?;
    println!("\nDone; all swept LEDs switched off.");
    Ok(())
}

fn all_off(out: &mut MidiOutputConnection, channels: &[u8], cc: bool) -> Result<()> {
    for ch in channels {
        let status = (if cc { 0xB0 } else { 0x90 }) | (ch - 1);
        for number in 0..=127u8 {
            out.send(&[status, number, 0x00])?;
        }
    }
    Ok(())
}
