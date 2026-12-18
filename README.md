# Techno Groovebox

Make techno with a **Pioneer DDJ-200**: an 8-track step sequencer with synthesized drums, bass and synths that you play and shape from the controller's pads, knobs and jog wheels. It's a normal Windows app, written in Rust.

## Start

1. Plug the DDJ-200 into the PC with the USB cable.
2. Close rekordbox, Serato and Mixxx if one is open, because they hold the controller.
3. Double-click **`Techno Groovebox.exe`** in this folder.
4. On first start, a yellow bar asks you to **Set up controller**.
   - For about two minutes the app asks you to press, turn or slide each control, and moves on by itself.
   - You only do this once. Redo it anytime with **Set up controller again** in the status bar.
5. Press the round **Play** button (or the space bar, or PLAY on the left deck).
6. Press **F1** or the **Manual** button for the built-in guide. It has a "Start here" page, an interactive picture of the DDJ-200 (point at any control to see what it does), and pages on making beats, shaping sounds, and tips & fixes. It always fits the window, and makes the window bigger if it's too small.

## Making a track

**The grid**
- 8 tracks: Kick, Clap, Snare, Closed hat, Open hat, Perc, Bass, Synth.
- Each step can be on or off, with a velocity. Pitched tracks also have a note.
- Click a square to switch it on or off. Right-click to edit it without switching. A velocity of 110 or more is an *accent* on the synths.
- Each track has **M** (mute) and **S** (solo) buttons, a light that flashes when it plays, and a level meter. Mute and solo apply to both patterns.
- **Patterns A and B:** each pattern has its **own steps and its own sounds**, so editing a sound on A never changes B. Switching waits for the end of the bar, and the sounds switch with the pattern.
  - **Copy** (top bar) duplicates the whole pattern, steps and sounds, into the other slot.
  - **Copy sound to A / B** (sound designer) copies just the selected track's sound.
  - The grid and the sound designer always show the selected pattern, marked by the **PATTERN A / B** label.

**The sound designer** (below the grid) edits the selected track (click a track's name):
- **Sound engine:** any track can use any of six engines.

  | Engine | Parameters |
  |---|---|
  | Kick drum | tune, pitch sweep, decay, click, tone, rumble tail |
  | Snare / rim | tuned body, snap, noise level / tone / decay |
  | Clap | tone, width, decay, snap, burst spread and count |
  | Hi-hat / cymbal | tone, decay, metallic vs. noise, brightness, resonance, swell |
  | FM percussion | pitch and pitch envelope, FM ratio / amount / decay, noise (toms, congas, blips, cowbells) |
  | Synth | see below |

- **Synth engine:**
  - 5 waveforms, octave, a detuned 2nd oscillator, sub and noise.
  - Low / band / high-pass filter with resonance and envelope.
  - ADSR envelope with a live graph, gate length.
  - Glide, chords (octave, fifth, minor, major, minor 7, sus 4, minor 9), accent.
  - LFO to the filter, vibrato.
- **Presets:** 32 factory presets, browsed with `<` `>` or the menu. They include:
  - kicks: 909, 808, rumble, hard;
  - bass: rolling bass, acid 303, Reese, sub;
  - synths: dub stab, chord pluck, hoover lead, warm pad;
  - plus toms, congas, cowbell, ride, shaker…
- **Randomize** rolls new settings around the defaults. **Init** goes back to the defaults. **Save preset** stores your sound under "My presets".
- **Track strip:** level, pan, drive, filter, delay send, reverb send.

**Knobs:**
- Drag up or right to turn them, hold Shift for fine moves, double-click to reset.
- Knobs tagged **HI / MID / LOW** or **CFX** are the ones the controller moves.
- **Right jog wheel:** turning it walks a glowing highlight across the knobs of the selected sound (engine knobs, then level, pan, drive, filter, delay, reverb). Touch the top plate and turn to change the highlighted knob.
  - The "RIGHT JOG" line in the sound designer shows which knob it's on and its value.
  - Clicking a knob with the mouse also makes it the jog's target.

**Master** (right panel):
- volume, drive and DJ filter;
- drums and synths level;
- a stereo ping-pong **delay** (time, feedback, tone, level);
- a **reverb** (size, damp, level);
- output meters.

**Live pads:** the pads play sounds, and while playing every hit is written into the pattern at the nearest step.
- Left pads 1-8 play the 8 tracks.
- Right pads 1-8 play notes in A minor on the selected synth, or on the bass.

**Files:**
- **Save / Open** use `.techno` projects, kept in `Documents\Techno Groovebox`. Projects from earlier versions open automatically (their sounds are copied to both patterns).
- **Export WAV** writes 4 bars of the current pattern (48 kHz, 16-bit stereo).
- **Autosave:** your work is saved every 20 seconds and on exit, and comes back next time.

## DDJ-200 controls

| Control | What it does |
|---|---|
| Pads, left deck / right deck | Steps 1-8 / 9-16 of the selected track |
| Left jog wheel, SHIFT + left pad | Choose track |
| Right jog wheel: turn the outer ring | Choose a sound knob (highlighted in the sound designer) |
| Right jog wheel: touch the top and turn | Change the highlighted knob |
| SHIFT + right jog wheel | Note or velocity of the selected step |
| PLAY / CUE / SYNC, left deck | Play-stop / stop / tap tempo |
| PLAY / CUE / SYNC, right deck | Mute track / live pads on-off / clear track |
| TEMPO slider left / right | Tempo 110-150 BPM / swing |
| Channel 1: HI, MID, LOW | The selected sound's 3 main knobs (tagged in the app) |
| Channel 1: CFX | Filter of the selected track |
| Channel 2: HI, MID, LOW | Delay level / reverb level / master drive |
| Channel 2: CFX | Master filter |
| Channel faders 1 / 2 | Drums level / synths level |
| Crossfader | Pattern A (left) / B (right) |
| HEADPHONE CUE 1 / 2 | Previous / next track |
| MASTER | Switch pattern A / B |
| Transition FX | Copy the pattern to the other slot |

**Lights:** the pads show the selected track's steps, and the playhead blinks across them. If your unit's lights don't respond, everything else still works. The **MIDI monitor** (status bar) shows every controller message and what it did.

## Where things are stored

| What | Where |
|---|---|
| Controller setup | `%APPDATA%\TechnoGroovebox\ddj200.toml` |
| My presets | `%APPDATA%\TechnoGroovebox\presets.json` |
| Autosave | `%APPDATA%\TechnoGroovebox\autosave.techno` |
| Songs and exports (default) | `Documents\Techno Groovebox` |

## Known limits

- **Delay:** Windows' normal audio mode adds about 30 ms on this PC. That's fine for programming, but noticeable when finger-drumming in live mode. A low-latency mode (WASAPI exclusive / ASIO) is the next audio task.
- **Bluetooth:** this PC has no Bluetooth adapter (the Logitech dongle is a Unifying receiver). The Bluetooth MIDI decoder (`crates/midi-io`) and the `ble-scan` / `ble-listen` test commands are ready for when one is plugged in.
- **Song length:** a song is two 16-step patterns, A and B. Longer arrangements are still to come.

## Building from source

Open PowerShell in this folder:

```powershell
cargo build -p dlltool-shim --release
```

```powershell
cargo build -p techno-groovebox --release
```

```powershell
Copy-Item "$HOME\.cache\techno-groovebox\target\release\techno-groovebox.exe" "Techno Groovebox.exe"
```

Run the 94 tests (sequencer timing, per-pattern sounds, every preset producing clean sound, pan, sends, solo, controller mapping with real DDJ-200 data, jog knob control, setup screen, presets, file upgrades, manual drawing, Bluetooth MIDI decoding):

```powershell
cargo test --workspace
```

| Crate | What it is |
|---|---|
| `crates/app` | The app: window and animated widgets (egui), audio output (cpal), controller connection with hot-plug (midir), setup screen, presets, files |
| `crates/engine` | Audio engine: sample-accurate sequencer, six sound engines with parameter tables and factory presets, stereo mixer, ping-pong delay, reverb, limiter. Real-time safe: no allocation or locks in the audio callback |
| `crates/controller` | Controller profile format, DDJ-200 control list, classifier and MIDI-to-action mapper |
| `crates/midi-io` | MIDI message parsing and Bluetooth (BLE) MIDI packet decoding |
| `crates/ddj-probe` | Command-line hardware test tool (below) |
| `tools/dlltool-shim` | Build helper for this PC's Rust setup (below) |

**Developer screenshot mode:** with `TG_SNAPSHOT=C:\path\shot.png`, the app saves a picture of its own window after a moment and quits.
- Optional settings: `TG_SNAPSHOT_TRACK=0-7` selects a track, `TG_SNAPSHOT_KNOB=n` puts the jog highlight on knob n, `TG_SNAPSHOT_MANUAL=0-4` opens a manual page, and `TG_SNAPSHOT_PLAY=1` plays with the speakers muted.
- This mode never writes the autosave and doesn't connect to the controller.

### Windows build notes

This PC uses Rust's GNU toolchain without Visual Studio or MinGW, so `.cargo/config.toml` holds three workarounds:

1. **Build output** goes to `C:\Users\PCP\.cache\techno-groovebox\target`.
2. **`dlltool` replacement** (`tools/dlltool-shim`): the Windows system crates need `dlltool`, which the minimal toolchain can't run. Build it once before anything else (first command above).
3. **LLVM linker** (`rust-lld`, ships with Rust): GNU ld mis-links the shim's import libraries.

To switch to the standard setup:
1. Install Visual Studio Build Tools (C++ workload) and run `rustup default stable-msvc`.
2. Delete `.cargo/config.toml` and `tools/dlltool-shim`, and remove `tools/dlltool-shim` from `Cargo.toml`.

**On a Mac:** delete `.cargo/config.toml`; everything else builds as is.

## Hardware test tool (`ddj-probe`)

The first-phase command-line tool, for checking the controller or audio delay in detail:

```powershell
cargo run -p ddj-probe -- ports
```

| Command | What it does |
|---|---|
| `ports` | List MIDI ports |
| `log [--record file.txt]` | Print every message with timing; optionally record it for replay tests |
| `capture` | Guided terminal walk through all 51 controls into `ddj200.toml` |
| `leds [--sweep]` | Test which lights the computer can switch on |
| `click [--buffer 256]` | Metronome plus a blip per pad press; reports dropouts and pad-to-sound delay |
| `ble-scan` / `ble-listen` | Find a Bluetooth MIDI device and decode its messages directly |

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in this work, as defined in the Apache-2.0 license, is dual licensed as above, without any additional terms or conditions.
