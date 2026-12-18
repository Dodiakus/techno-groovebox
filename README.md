<p align="center">
  <img src="docs/images/banner.svg" alt="Techno Groovebox: make techno with your DJ controller" width="100%">
</p>

<p align="center">
  <b>An 8-track techno groovebox you play from a DJ controller.</b><br>
  Program beats on the pads, shape drums and synths with the jog wheel and knobs, and perform it live.<br>
  Made for the Pioneer DDJ-200 and works with any MIDI controller. Free, open source, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/Dodiakus/techno-groovebox/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/github/v/release/Dodiakus/techno-groovebox?label=Download%20for%20Windows&style=for-the-badge&color=2EE6C5&labelColor=16181F"></a>
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-FF6940?style=for-the-badge&logo=rust&labelColor=16181F">
  <a href="#license"><img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-AA6EFF?style=for-the-badge&labelColor=16181F"></a>
</p>

<p align="center">
  <img src="docs/images/hero.png" alt="Techno Groovebox playing a beat: the step grid, the sound designer and the master section" width="100%">
</p>

## Highlights

<table>
  <tr>
    <td width="50%"><img src="docs/images/screenshot-main.png" alt="The step grid with eight tracks and the sound designer"></td>
    <td width="50%"><img src="docs/images/screenshot-sound.png" alt="The synth sound designer with the jog wheel on the Cutoff knob"></td>
  </tr>
  <tr>
    <td><b>Beats on the pads</b><br>16 steps × 8 tracks: kick, clap, snare, hats, perc, bass and synth. The pads light up with your pattern and the playhead runs across them.</td>
    <td><b>Shape every sound</b><br>Six sound engines and 32 presets. Turn the right jog wheel to pick any knob; touch the top and turn to change it.</td>
  </tr>
  <tr>
    <td><img src="docs/images/screenshot-learn.png" alt="Linking a knob in the app to a control on the controller"></td>
    <td><img src="docs/images/screenshot-manual.png" alt="The built-in manual with a picture of the DDJ-200"></td>
  </tr>
  <tr>
    <td><b>Any MIDI controller</b><br>Pick your device in the status bar and run the setup, or right-click any knob or button and choose <i>Learn from controller</i>.</td>
    <td><b>A manual that shows you</b><br>Press F1 and point at any control on the picture of the DDJ-200 to see what it does.</td>
  </tr>
</table>

## Get started

1. **Download** `TechnoGroovebox-windows-x64.exe` from the [latest release](https://github.com/Dodiakus/techno-groovebox/releases/latest). It's one file with nothing to install, for Windows 10 and 11.
   - The app isn't code-signed yet, so Windows may show "Windows protected your PC". Click **More info**, then **Run anyway**.
2. **Plug in your controller** with its USB cable. Close rekordbox, Serato or Mixxx if one is open, because they hold the controller.
3. **Start the app.** A yellow bar asks you to **Set up controller**.
   - The app asks you to press, turn or slide each control, and moves on by itself. You only do this once.
   - Using something other than a Pioneer DDJ? Click **No controller connected** in the status bar and choose your device first.
4. **Press Play**: the round button, the space bar, or PLAY on the controller. A starter groove plays right away.
5. **Press F1** for the built-in manual: a "Start here" page, an interactive picture of the DDJ-200, and pages on making beats, shaping sounds, and tips & fixes.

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
- Knobs tagged **HI / MID / LOW** or **CFX** are the ones the controller moves. Right-click any knob to link it to a control of your own (see "Any other MIDI controller").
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


## Controllers

### Pioneer DDJ-200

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

Other Pioneer DDJ controllers (DDJ-400, DDJ-FLX4, DDJ-SB3…) are found automatically too, and the same setup screen learns their controls. They haven't been tested yet.

### Any other MIDI controller

Pad controllers, knob boxes and keyboards from Akai, Novation, Arturia, Native Instruments and others work too:

1. **Choose the device:** click the controller name in the status bar and pick it from the list. The app remembers your choice and reconnects when you plug it back in. **Automatic** goes back to finding a Pioneer DDJ.
2. **Set up controller** asks for plain roles, most useful first:
   - 16 step pads, play / stop;
   - encoders to choose the track, choose a sound knob and change it;
   - sound knobs, filters, delay, reverb and drive, the level faders, tempo, swing and the pattern fader;
   - buttons for the track, pattern, mute, live pads, clear, tap tempo and shift.
   
   Skip anything your controller doesn't have, or press **Finish now** to keep what's learned so far.
3. **Link anything else:** right-click any knob, button, track name, mute / solo, the tempo, swing, pattern or LIVE PADS button, and choose **Learn from controller**. Then move a control on your hardware. Right-click again and choose **Forget controller link** to undo it.
   - Absolute knobs and faders, endless encoders and buttons (notes or CCs) all work.
   - A newly linked control takes over its messages from anything it was linked to before.

Each controller keeps its own setup, so you can switch between devices. Pad and button lights are on for Pioneer controllers; for others, turn them on in the status bar menu if your controller supports them.

## Where things are stored

| What | Where |
|---|---|
| Controller setups (one per device) | `%APPDATA%\TechnoGroovebox\controllers\<device>.toml` |
| Chosen MIDI device | `%APPDATA%\TechnoGroovebox\settings.json` |
| My presets | `%APPDATA%\TechnoGroovebox\presets.json` |
| Autosave | `%APPDATA%\TechnoGroovebox\autosave.techno` |
| Songs and exports (default) | `Documents\Techno Groovebox` |

A DDJ-200 setup made by version 0.3 (`ddj200.toml`) is picked up automatically.

## Known limits

- **Delay:** Windows' shared audio mode adds about 30 ms. That's fine for programming, but noticeable when finger-drumming in live mode. A low-latency mode (WASAPI exclusive / ASIO) is the next audio task.
- **Bluetooth:** the app uses USB MIDI for now. The Bluetooth MIDI decoder (`crates/midi-io`) and the `ble-scan` / `ble-listen` test commands are ready for the next step.
- **Song length:** a song is two 16-step patterns, A and B. Longer arrangements are still to come.
- **Mac:** the code is cross-platform, but there's no Mac build yet.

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

Run the 101 tests. They cover:
- sequencer timing, per-pattern sounds, and every preset producing clean sound;
- pan, sends and solo;
- controller mapping with real DDJ-200 data, plain-role setup for other controllers, and MIDI learn;
- jog knob control, encoders on knob roles, and the setup screen;
- presets, file upgrades, manual drawing, and Bluetooth MIDI decoding.

```powershell
cargo test --workspace
```

| Crate | What it is |
|---|---|
| `crates/app` | The app: window and animated widgets (egui), audio output (cpal), controller connection with device choice and hot-plug (midir), setup screen, MIDI learn, presets, files |
| `crates/engine` | Audio engine: sample-accurate sequencer, six sound engines with parameter tables and factory presets, stereo mixer, ping-pong delay, reverb, limiter. Real-time safe: no allocation or locks in the audio callback |
| `crates/controller` | Controller profile format, DDJ-200 and plain-role control lists, classifier and MIDI-to-action mapper |
| `crates/midi-io` | MIDI message parsing and Bluetooth (BLE) MIDI packet decoding |
| `crates/ddj-probe` | Command-line hardware test tool (below) |
| `tools/dlltool-shim` | Build helper for the minimal Windows toolchain (below) |

**Developer screenshots:** with `TG_SNAPSHOT=C:\path\shot.png`, the app saves a picture of its own window after a moment and quits. It never writes the autosave and doesn't connect to the controller.

| Setting | What it does |
|---|---|
| `TG_SNAPSHOT_TRACK=0-7` | Select a track |
| `TG_SNAPSHOT_KNOB=n` | Put the jog highlight on knob n |
| `TG_SNAPSHOT_MANUAL=0-4` | Open a manual page |
| `TG_SNAPSHOT_PLAY=1` | Play, with the speakers muted |
| `TG_SNAPSHOT_STARTER=1` | Show the starter song instead of your autosave |
| `TG_SNAPSHOT_LEARN=1` | Show the "link a control" banner |
| `TG_SNAPSHOT_SIZE=1600x980` | Window size |

The README pictures live in `docs/images`. `bash docs/art/render.sh` rebuilds the animated banner and renders the promo pictures from `docs/art/*.html` with headless Microsoft Edge.

### Windows build notes

The repository is set up for Rust's GNU toolchain without Visual Studio or MinGW, so `.cargo/config.toml` holds three workarounds:

1. **Build output** goes to a short path under `%USERPROFILE%\.cache\techno-groovebox\target`. Edit the paths in `.cargo/config.toml` for your own user folder.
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
