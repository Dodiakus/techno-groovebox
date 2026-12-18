//! The in-app manual: a friendly guide in its own window, sized to fit the
//! app (the app window grows if it is too small), with an interactive
//! picture of the DDJ-200.

use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2,
};

use crate::app::GrooveApp;
use crate::ui::TRACK_COLORS;
use crate::widgets::{ACCENT, BG_DEEP, BG_SUNK, TEXT_DIM, mix, pill};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Start,
    Controller,
    Beats,
    Sound,
    Tips,
}

impl Page {
    const ALL: [Page; 5] = [Page::Start, Page::Controller, Page::Beats, Page::Sound, Page::Tips];

    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }

    fn title(self) -> &'static str {
        match self {
            Page::Start => "Start here",
            Page::Controller => "Your DDJ-200",
            Page::Beats => "Making beats",
            Page::Sound => "Shaping sounds",
            Page::Tips => "Tips & fixes",
        }
    }
}

pub struct Manual {
    pub page: Page,
    sized: bool,
}

impl Manual {
    pub fn new(page: Page) -> Self {
        Self { page, sized: false }
    }
}

/// Smallest window that shows the manual comfortably.
const WANT: Vec2 = vec2(1240.0, 840.0);

/// Draw the manual if it is open.
pub fn show(app: &mut GrooveApp, ctx: &egui::Context) {
    let Some(manual) = &mut app.manual else { return };

    // First frame: grow the app window if the manual would be cramped.
    if !manual.sized {
        manual.sized = true;
        let (inner, monitor, maximized) =
            ctx.input(|i| (i.viewport().inner_rect, i.viewport().monitor_size, i.viewport().maximized));
        if let (Some(inner), Some(monitor), false) = (inner, monitor, maximized.unwrap_or(false)) {
            let size = inner.size();
            if size.x < WANT.x || size.y < WANT.y {
                let target = vec2(
                    size.x.max(WANT.x).min(monitor.x - 40.0),
                    size.y.max(WANT.y).min(monitor.y - 80.0),
                );
                if target.x > size.x || target.y > size.y {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
                }
            }
        }
    }

    let screen = ctx.content_rect();
    let size = vec2((screen.width() - 60.0).clamp(360.0, 1100.0), (screen.height() - 60.0).clamp(300.0, 780.0));
    let mut open = true;
    let mut page = manual.page;
    egui::Window::new(RichText::new("Techno Groovebox manual").strong())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(size)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .frame(
            Frame::window(&ctx.global_style())
                .fill(Color32::from_rgb(19, 21, 27))
                .inner_margin(Margin::same(16))
                .corner_radius(16),
        )
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                // Tabs.
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    for p in Page::ALL {
                        if pill(ui, page == p, p.title(), ACCENT, 160.0).clicked() {
                            page = p;
                        }
                        ui.add_space(4.0);
                    }
                    ui.add_space(12.0);
                    ui.label(RichText::new("F1 opens this manual\nEsc closes it").size(11.0).color(TEXT_DIM));
                });
                ui.separator();
                // Page: stacked top to bottom, scrolling inside the window.
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("manual", page as u8))
                        .max_height(size.y - 10.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width() - 12.0);
                            match page {
                                Page::Start => start_page(ui),
                                Page::Controller => controller_page(ui),
                                Page::Beats => beats_page(ui),
                                Page::Sound => sound_page(ui),
                                Page::Tips => tips_page(ui),
                            }
                            ui.add_space(20.0);
                        });
                });
            });
        });
    if let Some(m) = &mut app.manual {
        m.page = page;
    }
    if !open {
        app.manual = None;
    }
}

// ---- text helpers ---------------------------------------------------------------

fn h1(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(26.0).strong().color(Color32::WHITE));
    ui.add_space(4.0);
}

fn h2(ui: &mut egui::Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(text).size(18.0).strong().color(ACCENT));
    ui.add_space(2.0);
}

fn para(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(14.0).color(Color32::from_gray(215)));
}

fn dim(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(TEXT_DIM));
}

/// A bold lead-in followed by an explanation.
fn item(ui: &mut egui::Ui, title: &str, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("•").size(14.0).color(ACCENT));
        ui.label(RichText::new(title).size(14.0).strong().color(Color32::WHITE));
        ui.label(RichText::new(text).size(14.0).color(Color32::from_gray(205)));
    });
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    Frame::new().fill(BG_SUNK).corner_radius(12).inner_margin(Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(8.0);
}

fn step_card(ui: &mut egui::Ui, n: usize, title: &str, text: &str) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 17.0, ACCENT);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, n.to_string(), FontId::proportional(18.0), BG_DEEP);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(16.0).strong().color(Color32::WHITE));
                para(ui, text);
            });
        });
    });
}

fn keys(ui: &mut egui::Ui, key: &str, what: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(" {key} "))
                .monospace()
                .size(13.0)
                .color(Color32::WHITE)
                .background_color(Color32::from_rgb(52, 57, 72)),
        );
        para(ui, what);
    });
}

// ---- pages ------------------------------------------------------------------------

fn start_page(ui: &mut egui::Ui) {
    h1(ui, "Welcome to Techno Groovebox");
    para(ui, "Make techno by pressing pads and turning knobs. Three steps to your first beat:");
    ui.add_space(10.0);
    step_card(
        ui,
        1,
        "Plug in your controller and set it up once",
        "Connect the DDJ-200 (or any MIDI controller) with its USB cable. Click \"Set up controller\" (yellow bar \
         or status bar) and do what each step says: press, turn or slide. It takes a few minutes and the app \
         remembers it.",
    );
    step_card(
        ui,
        2,
        "Press Play",
        "Use the round button, the space bar, or PLAY on the left deck. A starter groove plays right away.",
    );
    step_card(
        ui,
        3,
        "Change the beat and the sounds",
        "Press pads to switch steps on and off. Click a track name, then turn knobs to shape its sound, or \
         pick a preset with < and >.",
    );

    h2(ui, "What's on the screen");
    item(ui, "Top bar:", "play, tempo, swing, patterns A / B, live pads, the waveform, and the file buttons.");
    item(ui, "Grid:", "8 tracks x 16 steps. Lit squares play. The white glow shows where the music is.");
    item(ui, "Sound designer:", "below the grid. Every knob for the track you clicked.");
    item(ui, "Master:", "on the right. Overall volume, drive, filter, delay and reverb.");
    item(ui, "Status bar:", "your sound card, the controller, setup, and the MIDI monitor.");

    h2(ui, "Keyboard");
    keys(ui, "Space", "Play / stop");
    keys(ui, "F1", "Open this manual");
    keys(ui, "Esc", "Close this manual");
}

fn beats_page(ui: &mut egui::Ui) {
    h1(ui, "Making beats");

    h2(ui, "The grid");
    item(ui, "Click a square", "to switch that step on or off. Brighter = louder (velocity).");
    item(ui, "Right-click a square", "to edit it without switching: velocity, and the note for bass, synth and perc.");
    item(ui, "Velocity 110 or more", "is an accent: synths get punchier and brighter.");
    item(ui, "M and S", "mute or solo a track. They apply to both patterns.");
    item(ui, "On the controller:", "left pads = steps 1-8, right pads = steps 9-16 of the selected track.");

    h2(ui, "Patterns A and B");
    para(
        ui,
        "A song has two patterns. Each pattern has its own steps AND its own sounds, so B can be a \
         breakdown with a filtered bass while A keeps the full kick.",
    );
    item(ui, "Switch:", "click A or B, use the crossfader, or press MASTER. While playing, the switch waits for the bar to finish.");
    item(ui, "Copy:", "copies the whole pattern (steps and sounds) into the other one.");
    item(ui, "Copy sound to A / B:", "in the sound designer, copies just the selected track's sound.");
    dim(ui, "The grid and the sound designer always show the pattern that is selected.");

    h2(ui, "Live pads");
    para(ui, "Turn on LIVE PADS (top bar, or CUE on the right deck) to play like an instrument:");
    item(ui, "Left pads 1-8", "play the 8 tracks.");
    item(ui, "Right pads 1-8", "play notes (A minor) on the bass, or on the synth if it is selected.");
    item(ui, "While playing,", "every hit is written into the pattern at the nearest step.");

    h2(ui, "Tempo and swing");
    item(ui, "Tempo:", "drag the BPM number, press Tap in time, or use the left TEMPO slider (110-150).");
    item(ui, "Swing:", "the Swing knob or the right TEMPO slider. 50% is straight, around 58% feels loose.");

    h2(ui, "Saving");
    item(ui, "Save / Open:", "projects are .techno files in Documents\\Techno Groovebox.");
    item(ui, "Export WAV:", "4 bars of the current pattern, ready for any other music software.");
    item(ui, "Autosave:", "your work is kept automatically and comes back next time.");
}

fn sound_page(ui: &mut egui::Ui) {
    h1(ui, "Shaping sounds");
    para(ui, "Click a track name. Everything about its sound is in the sound designer below the grid.");

    h2(ui, "Sound engines");
    let engines: [(&str, &str, Color32); 6] = [
        ("Kick drum", "Tune, pitch sweep, decay, click, tone and a rumble tail.", TRACK_COLORS[0]),
        ("Snare / rim", "A tuned body plus noise. Short = rim shot, long = fat snare.", TRACK_COLORS[2]),
        ("Clap", "Bursts of noise. More bursts and spread = wider clap.", TRACK_COLORS[1]),
        ("Hi-hat / cymbal", "Metallic tones and noise. Short = closed hat, long = open hat or ride.", TRACK_COLORS[3]),
        ("FM percussion", "Toms, congas, cowbells and blips.", TRACK_COLORS[5]),
        ("Synth", "Basses, acid lines, stabs, chords, leads and pads.", TRACK_COLORS[7]),
    ];
    for (name, what, color) in engines {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 5.0, color);
            ui.label(RichText::new(name).size(14.0).strong().color(color));
            para(ui, what);
        });
    }
    dim(ui, "Any track can use any engine. Pick it in the first menu of the sound designer.");

    h2(ui, "Presets");
    item(ui, "< and >", "step through the factory presets. The menu between them lists them all.");
    item(ui, "Randomize", "gives new settings around the defaults. Press it again until you like it.");
    item(ui, "Init", "goes back to the plain default sound.");
    item(ui, "Save preset", "keeps your sound under \"My presets\" for any project.");

    h2(ui, "Knobs");
    item(ui, "Mouse:", "drag up or right to turn. Hold Shift for fine moves. Double-click to reset.");
    item(ui, "Right jog wheel:", "turn the outer ring to move the glowing highlight to a knob, then touch the top of the wheel and turn to change it.");
    item(ui, "HI / MID / LOW tags:", "those three knobs follow channel 1's HI, MID and LOW knobs on the DDJ-200.");

    h2(ui, "The track strip and master");
    item(ui, "Track:", "Level, Pan, Drive (grit), Filter, and how much goes to the Delay and Reverb.");
    item(ui, "Master:", "Volume, Drive, Filter (for build-ups), Delay time / feedback / tone, Reverb size / damp.");

    h2(ui, "Recipes");
    card(ui, |ui| {
        item(ui, "Rolling techno bass:", "Bass > Rolling Bass. Steps on the off-beats, Cutoff low, a little Drive.");
        item(ui, "Acid line:", "Bass > Acid 303. Some steps at velocity 110+ for accents, sweep Cutoff with the right jog.");
        item(ui, "Dub chords:", "Synth > Dub Stab. Delay and Reverb sends up, Delay time 3/16.");
        item(ui, "Rumble kick:", "Kick > Rumble, Reverb send around 30%, Master filter slightly left.");
        item(ui, "Breakdown:", "copy A to B, then on B turn the kick Level down and the bass Cutoff low.");
    });
}

fn tips_page(ui: &mut egui::Ui) {
    h1(ui, "Tips & fixes");
    h2(ui, "The controller does nothing");
    item(ui, "Check the status bar:", "it should say \"... connected\". If not, check the USB cable.");
    item(ui, "Close other DJ apps:", "rekordbox, Serato or Mixxx can hold the controller.");
    item(ui, "One copy at a time:", "only one Techno Groovebox window can use the controller.");
    item(ui, "Set up controller again:", "status bar button. Takes a few minutes.");
    item(ui, "MIDI monitor:", "status bar. Move a control and see what arrives and what it did.");

    h2(ui, "Other controllers");
    item(
        ui,
        "Pick your device:",
        "click the controller name in the status bar and choose it. \"Automatic\" finds a Pioneer DDJ.",
    );
    item(
        ui,
        "Set it up:",
        "Set up controller asks for plain roles (step pads, play, encoders, knobs). Skip what it doesn't \
         have, or press Finish now.",
    );
    item(
        ui,
        "Link anything:",
        "right-click any knob, slider or button in the app, choose Learn from controller, then move a \
         control. Right-click again to forget the link.",
    );
    item(
        ui,
        "Each controller keeps its own setup:",
        "switch devices in the status bar and the app loads the right one.",
    );
    item(
        ui,
        "Lights:",
        "the pad lights are on for Pioneer controllers. Switch them in the status bar menu.",
    );

    h2(ui, "No sound");
    item(ui, "Restart audio:", "if the status bar shows \"No sound\", click Restart audio.");
    item(ui, "Check levels:", "track Level, the Drums / Synths knobs, Master volume, and that nothing is muted (M).");

    h2(ui, "Timing feels late");
    para(
        ui,
        "Windows adds about 30 ms of sound delay in normal mode. Programming steps is not affected; \
         finger-drumming in live mode can feel a little late.",
    );

    h2(ui, "Where your files are");
    item(ui, "Songs and exports:", "Documents\\Techno Groovebox");
    item(ui, "Controller setup, presets, autosave:", "%APPDATA%\\TechnoGroovebox");
}

// ---- interactive controller picture ----------------------------------------------

#[derive(Clone, Copy)]
enum Shape {
    Circle(f32, f32, f32),
    Rect(f32, f32, f32, f32),
}

struct Part {
    shape: Shape,
    name: &'static str,
    what: &'static str,
    color: Color32,
}

const JOG: Color32 = Color32::from_rgb(70, 76, 94);
const PAD: Color32 = Color32::from_rgb(120, 60, 70);
const BTN: Color32 = Color32::from_rgb(58, 63, 78);
const KNOB: Color32 = Color32::from_rgb(52, 56, 70);
/// Index of the first mixer part in `parts()`.
const MIXER_START: usize = 14;

/// The DDJ-200, drawn on a 100 x 44 grid.
fn parts() -> Vec<Part> {
    use Shape::{Circle, Rect};
    let p = |shape, name, what, color| Part { shape, name, what, color };
    let mut v = vec![
        p(Circle(20.0, 15.0, 10.5), "Left jog wheel", "Turn it to choose a track (top or outer ring).", JOG),
        p(Rect(2.5, 6.0, 2.5, 20.0), "Left TEMPO slider", "Tempo, from 110 to 150 BPM.", BTN),
        p(Rect(12.0, 29.0, 20.0, 9.5), "Left pads 1-8", "Steps 1-8 of the selected track. With LIVE PADS on: play the 8 tracks.", PAD),
        p(Circle(7.0, 30.0, 1.8), "SHIFT (left)", "Hold it and press a left pad to choose that track.", BTN),
        p(Circle(7.0, 35.0, 1.8), "CUE (left)", "Stop and go back to step 1.", BTN),
        p(Circle(7.0, 40.0, 1.8), "PLAY (left)", "Play / stop.", BTN),
        p(Circle(34.0, 30.0, 1.8), "BEAT SYNC (left)", "Tap tempo: press it in time three or more times.", BTN),
        p(Circle(80.0, 15.0, 10.5), "Right jog wheel", "Turn the outer ring to choose a sound knob. Touch the top and turn to change it. Hold SHIFT and turn to change the selected step's note or velocity.", JOG),
        p(Rect(95.0, 6.0, 2.5, 20.0), "Right TEMPO slider", "Swing.", BTN),
        p(Rect(68.0, 29.0, 20.0, 9.5), "Right pads 1-8", "Steps 9-16 of the selected track. With LIVE PADS on: play notes on the bass or synth.", PAD),
        p(Circle(93.0, 30.0, 1.8), "SHIFT (right)", "Hold it and turn the right jog to change step notes.", BTN),
        p(Circle(93.0, 35.0, 1.8), "CUE (right)", "LIVE PADS on / off.", BTN),
        p(Circle(93.0, 40.0, 1.8), "PLAY (right)", "Mute the selected track.", BTN),
        p(Circle(66.0, 30.0, 1.8), "BEAT SYNC (right)", "Clear the selected track in this pattern.", BTN),
        p(Rect(46.5, 4.0, 7.0, 2.6), "MASTER", "Switch between pattern A and B.", BTN),
        p(Rect(46.5, 8.0, 7.0, 2.6), "Transition FX", "Copy this pattern into the other one.", BTN),
        p(Rect(43.0, 38.0, 14.0, 2.2), "Crossfader", "Left = pattern A, right = pattern B (switches at the next bar).", BTN),
    ];
    let ch1: [(&str, &str); 4] = [
        ("HI (channel 1)", "First main knob of the selected sound (tagged HI in the app)."),
        ("MID (channel 1)", "Second main knob of the selected sound (tagged MID)."),
        ("LOW (channel 1)", "Third main knob of the selected sound (tagged LOW)."),
        ("CFX (channel 1)", "Filter of the selected track: left = darker, right = thinner."),
    ];
    let ch2: [(&str, &str); 4] = [
        ("HI (channel 2)", "Delay level."),
        ("MID (channel 2)", "Reverb level."),
        ("LOW (channel 2)", "Master drive (grit)."),
        ("CFX (channel 2)", "Master filter, great for build-ups."),
    ];
    for (i, ((n1, w1), (n2, w2))) in ch1.iter().zip(ch2.iter()).enumerate() {
        let y = 6.0 + i as f32 * 5.0;
        v.push(p(Circle(41.5, y, 1.9), n1, w1, KNOB));
        v.push(p(Circle(58.5, y, 1.9), n2, w2, KNOB));
    }
    v.push(p(Rect(39.5, 24.5, 4.0, 2.2), "HEADPHONE CUE 1", "Choose the previous track.", BTN));
    v.push(p(Rect(56.5, 24.5, 4.0, 2.2), "HEADPHONE CUE 2", "Choose the next track.", BTN));
    v.push(p(Rect(40.5, 28.0, 2.0, 8.5), "Channel fader 1", "Drums level.", BTN));
    v.push(p(Rect(57.5, 28.0, 2.0, 8.5), "Channel fader 2", "Synths level (bass + synth).", BTN));
    v
}

fn controller_page(ui: &mut egui::Ui) {
    h1(ui, "Your DDJ-200");
    para(ui, "Point at any control on the picture to see what it does.");
    ui.add_space(10.0);

    let width = ui.available_width().min(900.0);
    let unit = width / 100.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0 * unit), Sense::hover());
    let at = |x: f32, y: f32| pos2(rect.left() + x * unit, rect.top() + y * unit);
    let painter = ui.painter_at(rect.expand(4.0));
    painter.rect_filled(rect, 18.0, Color32::from_rgb(26, 28, 36));
    painter.rect_stroke(rect, 18.0, Stroke::new(1.5, Color32::from_rgb(48, 52, 64)), StrokeKind::Inside);
    let mixer = Rect::from_min_max(at(37.0, 2.0), at(63.0, 41.5));
    painter.rect_filled(mixer, 10.0, Color32::from_rgb(21, 23, 30));

    let pointer = resp.hover_pos();
    let parts = parts();
    let mut hovered: Option<&Part> = None;
    for part in &parts {
        let hit = match part.shape {
            Shape::Circle(x, y, r) => pointer.is_some_and(|p| p.distance(at(x, y)) <= r * unit),
            Shape::Rect(x, y, w, h) => {
                pointer.is_some_and(|p| Rect::from_min_size(at(x, y), vec2(w * unit, h * unit)).contains(p))
            }
        };
        if hit {
            hovered = Some(part);
        }
        let fill = if hit { ACCENT } else { part.color };
        match part.shape {
            Shape::Circle(x, y, r) => {
                let c = at(x, y);
                painter.circle_filled(c, r * unit, fill);
                if r > 5.0 {
                    // Jog wheel details: top plate and ring.
                    painter.circle_filled(c, r * unit * 0.72, mix(fill, Color32::from_rgb(20, 22, 28), 0.45));
                    painter.circle_stroke(c, r * unit * 0.86, Stroke::new(1.0, Color32::from_white_alpha(40)));
                }
            }
            Shape::Rect(x, y, w, h) => {
                let r = Rect::from_min_size(at(x, y), vec2(w * unit, h * unit));
                if part.name.contains("pads") {
                    for row in 0..2 {
                        for col in 0..4 {
                            let pw = r.width() / 4.0;
                            let ph = r.height() / 2.0;
                            let pad = Rect::from_min_size(
                                pos2(r.left() + col as f32 * pw, r.top() + row as f32 * ph),
                                vec2(pw, ph),
                            )
                            .shrink(unit * 0.5);
                            painter.rect_filled(pad, 4.0, fill);
                        }
                    }
                } else {
                    painter.rect_filled(r, 4.0, fill);
                }
            }
        }
    }

    let caption = |x: f32, y: f32, text: &str| {
        painter.text(at(x, y), Align2::CENTER_CENTER, text, FontId::proportional(11.0), TEXT_DIM);
    };
    caption(20.0, 27.3, "choose track");
    caption(80.0, 27.3, "choose / change knobs");
    caption(50.0, 1.4, "MIXER");

    ui.add_space(10.0);
    card(ui, |ui| match hovered {
        Some(part) => {
            ui.label(RichText::new(part.name).size(18.0).strong().color(ACCENT));
            para(ui, part.what);
        }
        None => {
            ui.label(RichText::new("Point at a control").size(18.0).strong().color(Color32::WHITE));
            para(ui, "Jog wheels, pads, buttons, knobs and faders all light up when you point at them.");
        }
    });

    h2(ui, "Everything at a glance");
    let sections: [(&str, Vec<&Part>); 3] = [
        ("Left deck", parts[..7].iter().collect()),
        ("Right deck", parts[7..MIXER_START].iter().collect()),
        ("Mixer", parts[MIXER_START..].iter().collect()),
    ];
    for (title, list) in sections {
        ui.label(RichText::new(title).size(15.0).strong().color(Color32::WHITE));
        for part in list {
            item(ui, &format!("{}:", part.name), part.what);
        }
        ui.add_space(6.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_fits_on_the_drawing_and_is_unique() {
        let parts = parts();
        let mut names: Vec<&str> = parts.iter().map(|p| p.name).collect();
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(n, names.len());
        for part in &parts {
            let (x0, y0, x1, y1) = match part.shape {
                Shape::Circle(x, y, r) => (x - r, y - r, x + r, y + r),
                Shape::Rect(x, y, w, h) => (x, y, x + w, y + h),
            };
            assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= 100.0 && y1 <= 44.0, "{}", part.name);
        }
        assert_eq!(parts[MIXER_START].name, "MASTER");
    }
}
