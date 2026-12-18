//! `ble-scan` / `ble-listen`: Bluetooth LE MIDI tested directly over GATT.
//!
//! On macOS, pair the DDJ-200 in Audio MIDI Setup instead: it then shows up
//! as an ordinary MIDI port and `ports`/`log` work unchanged. On Windows the
//! OS has no finished BLE-MIDI transport yet, so this talks to the device
//! itself and decodes packets with `midi_io::ble`.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use btleplug::api::{Central, CentralState, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::{Adapter, Manager};
use futures::StreamExt;
use midi_io::MidiMessage;
use midi_io::ble::{BleMidiDecoder, CHARACTERISTIC_UUID, SERVICE_UUID};
use midi_io::message::hex;
use uuid::Uuid;

const NO_ADAPTER: &str = "No Bluetooth adapter found on this computer.\n\
    Note: Logitech Unifying / Bolt / Lightspeed USB receivers are not Bluetooth.\n\
    Plug in a Bluetooth 4.0+ (LE) USB adapter, or keep using the USB cable.";

fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().context("starting async runtime")
}

async fn first_adapter() -> Result<Option<Adapter>> {
    let manager = match Manager::new().await {
        Ok(m) => m,
        Err(e) => {
            println!("Bluetooth is not available: {e}\n{NO_ADAPTER}");
            return Ok(None);
        }
    };
    let adapters = manager.adapters().await.unwrap_or_default();
    let Some(adapter) = adapters.into_iter().next() else {
        println!("{NO_ADAPTER}");
        return Ok(None);
    };
    let info = adapter.adapter_info().await.unwrap_or_else(|_| "?".into());
    println!("Bluetooth adapter: {info}");
    if let Ok(CentralState::PoweredOff) = adapter.adapter_state().await {
        println!("Bluetooth is turned off. Turn it on (Windows: Settings > Bluetooth & devices).");
        return Ok(None);
    }
    Ok(Some(adapter))
}

pub fn scan(seconds: u64, all: bool) -> Result<()> {
    runtime()?.block_on(async move {
        let Some(adapter) = first_adapter().await? else { return Ok(()) };
        adapter.start_scan(ScanFilter::default()).await.context("starting the Bluetooth scan")?;
        println!("Scanning for {seconds} s ...");
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        let peripherals = adapter.peripherals().await?;
        let _ = adapter.stop_scan().await;

        let midi = Uuid::from_u128(SERVICE_UUID);
        let total = peripherals.len();
        let mut shown = 0;
        for p in peripherals {
            let Ok(Some(props)) = p.properties().await else { continue };
            let name = props.local_name.clone().or_else(|| props.advertisement_name.clone()).unwrap_or_default();
            let is_midi = props.services.contains(&midi);
            let is_ddj = name.to_lowercase().contains("ddj");
            if !(all || is_midi || is_ddj) {
                continue;
            }
            shown += 1;
            println!(
                "  {:<26} {}  rssi {:>4}  {}{}",
                if name.is_empty() { "(no name)" } else { name.as_str() },
                props.address,
                props.rssi.map(|r| r.to_string()).unwrap_or_else(|| "?".into()),
                if is_midi { "[BLE-MIDI] " } else { "" },
                if is_ddj { "[DDJ]" } else { "" }
            );
        }
        println!(
            "{total} device(s) seen, {shown} shown{}.",
            if all { "" } else { " (MIDI/DDJ only; --all shows everything)" }
        );
        if shown == 0 && !all {
            println!(
                "No BLE-MIDI device found. Put the DDJ-200 in Bluetooth mode and make sure no \
                 phone is connected to it (see README)."
            );
        }
        Ok(())
    })
}

pub fn listen(name_pattern: &str, seconds: u64) -> Result<()> {
    let pattern = name_pattern.to_lowercase();
    let stdin = crate::ports::stdin_lines();
    runtime()?.block_on(async move {
        let Some(adapter) = first_adapter().await? else { return Ok(()) };
        adapter.start_scan(ScanFilter::default()).await.context("starting the Bluetooth scan")?;
        println!("Looking for a BLE-MIDI device named like '{name_pattern}' (up to 15 s) ...");

        let midi_service = Uuid::from_u128(SERVICE_UUID);
        let give_up = Instant::now() + Duration::from_secs(15);
        let (peripheral, name) = 'search: loop {
            if Instant::now() > give_up {
                let _ = adapter.stop_scan().await;
                bail!("no matching device. Is the DDJ-200 in Bluetooth mode and free (no phone connected)?");
            }
            for p in adapter.peripherals().await? {
                if let Ok(Some(props)) = p.properties().await {
                    let name = props.local_name.or(props.advertisement_name).unwrap_or_default();
                    if name.to_lowercase().contains(&pattern) || props.services.contains(&midi_service) {
                        break 'search (p, name);
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        };
        let _ = adapter.stop_scan().await;

        println!("Connecting to '{name}' ...");
        peripheral
            .connect_with_timeout(Duration::from_secs(15))
            .await
            .context("connecting (if Windows asks to pair, pair it in Settings first)")?;
        peripheral.discover_services().await.context("discovering GATT services")?;
        let char_uuid = Uuid::from_u128(CHARACTERISTIC_UUID);
        let Some(characteristic) = peripheral.characteristics().into_iter().find(|c| c.uuid == char_uuid)
        else {
            let _ = peripheral.disconnect().await;
            bail!("connected, but '{name}' has no BLE-MIDI characteristic");
        };
        // The BLE-MIDI spec has the central read the characteristic once after connecting.
        let _ = peripheral.read(&characteristic).await;
        peripheral.subscribe(&characteristic).await.context("subscribing to MIDI notifications")?;
        let mut notifications = peripheral.notifications().await?;
        println!("Connected. Move controls on the DDJ-200. Enter stops (or after {seconds} s).");

        let mut decoder = BleMidiDecoder::new();
        let start = Instant::now();
        let end = start + Duration::from_secs(seconds);
        let (mut packets, mut messages, mut errors) = (0u64, 0u64, 0u64);
        let mut last_arrival: Option<Instant> = None;

        while Instant::now() < end && stdin.try_recv().is_err() {
            match tokio::time::timeout(Duration::from_millis(100), notifications.next()).await {
                Ok(Some(n)) if n.uuid == char_uuid => {
                    packets += 1;
                    let now = Instant::now();
                    let delta = last_arrival
                        .map(|l| format!("+{:.1}ms", now.duration_since(l).as_secs_f64() * 1000.0))
                        .unwrap_or_default();
                    last_arrival = Some(now);
                    println!(
                        "{:>8.3}s {:>9}  packet [{}]",
                        now.duration_since(start).as_secs_f64(),
                        delta,
                        hex(&n.value)
                    );
                    let result = decoder.decode(&n.value, |e| {
                        messages += 1;
                        println!(
                            "                     ts {:>4} ms  {:<9}  {}",
                            e.timestamp_ms,
                            hex(&e.bytes),
                            MidiMessage::parse(&e.bytes)
                        );
                    });
                    if let Err(e) = result {
                        errors += 1;
                        println!("                     decode error: {e}");
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => {
                    println!("Notification stream ended (device disconnected?).");
                    break;
                }
                Err(_) => {} // no packet within 100 ms
            }
        }
        let _ = peripheral.disconnect().await;
        println!("\n{packets} packets, {messages} MIDI messages, {errors} decode errors.");
        Ok(())
    })
}
