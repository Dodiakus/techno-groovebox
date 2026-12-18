//! Drawing the window: transport, animated step grid, sound designer,
//! master section, status bar and the controller setup screen.

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Rect, RichText, Sense,
    Stroke, StrokeKind, text::LayoutJob, text::TextFormat, vec2,
};
use engine::{
    MAX_PARAMS, STEPS, SoundEngine, TRACKS, TrackKind, matching_preset, note_name, presets_for, sound,
};

use crate::app::{GrooveApp, LIVE_NOTES, TRACK_KNOBS, pattern_name};
use crate::widgets::{
    ACCENT, BG_CARD, BG_SUNK, Knob, LINE, TEXT_DIM, envelope_graph, focus_ring, hmeter, knob, mini_toggle, mix,
    pill, play_button, scope, vmeter,
};

pub const TRACK_COLORS: [Color32; TRACKS] = [
    Color32::from_rgb(255, 105, 64),
    Color32::from_rgb(255, 196, 70),
    Color32::from_rgb(244, 114, 182),
    Color32::from_rgb(102, 217, 255),
    Color32::from_rgb(82, 140, 255),
    Color32::from_rgb(132, 230, 120),
    Color32::from_rgb(170, 110, 255),
    Color32::from_rgb(255, 92, 200),
];
const GREEN: Color32 = Color32::from_rgb(110, 220, 120);
const RED: Color32 = Color32::from_rgb(255, 80, 96);
const AMBER: Color32 = Color32::from_rgb(255, 190, 80);
const BAR_BG: Color32 = Color32::from_rgb(12, 13, 17);
const PAGE_BG: Color32 = Color32::from_rgb(15, 16, 21);


pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PAGE_BG;
    v.window_fill = Color32::from_rgb(22, 24, 31);
    v.extreme_bg_color = Color32::from_rgb(10, 11, 14);
    v.faint_bg_color = Color32::from_rgb(24, 26, 33);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.window_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0, LINE);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(32, 35, 45);
    v.widgets.inactive.bg_fill = Color32::from_rgb(32, 35, 45);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(46, 50, 63);
    v.widgets.hovered.bg_fill = Color32::from_rgb(46, 50, 63);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(58, 63, 79);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 5.0);
        s.spacing.slider_width = 140.0;
    });
}

pub fn draw(app: &mut GrooveApp, ui: &mut egui::Ui) {
    let now = ui.ctx().input(|i| i.time);
    egui::Panel::top("transport").frame(Frame::new().fill(BAR_BG).inner_margin(Margin::symmetric(14, 8))).show(
        ui,
        |ui| top_bar(app, ui),
    );
    egui::Panel::bottom("status").frame(Frame::new().fill(BAR_BG).inner_margin(Margin::symmetric(14, 6))).show(
        ui,
        |ui| status_bar(app, ui),
    );
    egui::Panel::right("master")
        .resizable(false)
        .exact_size(316.0)
        .frame(Frame::new().fill(PAGE_BG).inner_margin(Margin::same(12)))
        .show(ui, |ui| master_panel(app, ui));
    egui::CentralPanel::default().frame(Frame::new().fill(PAGE_BG).inner_margin(Margin::same(14))).show(ui, |ui| {
        if app.wizard.is_some() {
            wizard_view(app, ui);
        } else {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| main_view(app, ui, now));
        }
    });
    preset_dialog(app, ui.ctx());
    crate::manual::show(app, ui.ctx());
}

// ---- top bar -----------------------------------------------------------------

fn brand(ui: &mut egui::Ui) {
    let mut job = LayoutJob::default();
    for (i, ch) in "TECHNO".chars().enumerate() {
        let fmt = TextFormat { font_id: FontId::proportional(19.0), color: TRACK_COLORS[i % TRACKS], ..Default::default() };
        job.append(&ch.to_string(), 0.5, fmt);
    }
    job.append("GROOVEBOX", 6.0, TextFormat { font_id: FontId::proportional(19.0), color: Color32::WHITE, ..Default::default() });
    ui.label(job);
}

fn small_caption(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(10.0).color(TEXT_DIM));
}

fn top_bar(app: &mut GrooveApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        brand(ui);
        ui.add_space(14.0);

        let playing = app.playing();
        let phase = app.audio.as_ref().map(|a| a.status.phase()).unwrap_or(0.0);
        let pulse = if playing { (1.0 - (phase % 4.0) / 4.0).powi(3) } else { 0.0 };
        let play = play_button(ui, playing, pulse).on_hover_text("Play / stop (space bar, PLAY on the left deck)");
        if play.clicked() {
            app.toggle_play();
        }
        learn_menu(app, &play, "transport.play", "Play / stop", true);
        ui.add_space(6.0);

        ui.vertical(|ui| {
            small_caption(ui, "TEMPO");
            ui.horizontal(|ui| {
                let tempo = ui.add(
                    egui::DragValue::new(&mut app.project.bpm)
                        .range(60.0..=200.0)
                        .speed(0.2)
                        .fixed_decimals(1)
                        .suffix(" BPM"),
                );
                learn_menu(app, &tempo, "tempo", "Tempo (60-200 BPM)", false);
                if ui.small_button("Tap").on_hover_text("Click in time (or SYNC on the left deck)").clicked() {
                    app.tap_tempo();
                }
            });
        });
        let mut swing = (app.project.swing - 0.5) / 0.25;
        let k = Knob::new("Swing", format!("{:.0}%", app.project.swing * 100.0), ACCENT).size(30.0);
        let sresp = knob(ui, &mut swing, k);
        if sresp.changed() {
            app.project.swing = 0.5 + swing * 0.25;
        }
        learn_menu(app, &sresp, "swing", "Swing", false);

        ui.separator();
        ui.vertical(|ui| {
            small_caption(ui, "PATTERN");
            ui.horizontal(|ui| {
                for i in 0..2 {
                    let presp = pill(ui, app.project.active_pattern == i, pattern_name(i), ACCENT, 36.0);
                    if presp.clicked() {
                        app.project.active_pattern = i;
                    }
                    let id = if i == 0 { "pattern.a" } else { "pattern.b" };
                    learn_menu(app, &presp, id, &format!("Pattern {}", pattern_name(i)), true);
                }
                if ui.small_button("Copy").on_hover_text("Copy this pattern into the other slot").clicked() {
                    app.copy_pattern();
                }
            });
        });
        ui.separator();
        let live = pill(ui, app.live, "LIVE PADS", RED, 96.0).on_hover_text("Pads play sounds instead of switching steps; hits are recorded while playing (CUE on the right deck)");
        if live.clicked() {
            app.live = !app.live;
        }
        learn_menu(app, &live, "live", "Live pads on / off", true);
        ui.add_space(6.0);
        scope(ui, vec2(190.0, 46.0), &app.motion.scope, ACCENT).on_hover_text("Output waveform");

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Export WAV").on_hover_text("Save 4 bars of this pattern as a WAV file").clicked() {
                app.export_wav();
            }
            if ui.button("Save as").clicked() {
                app.save(true);
            }
            if ui.button("Save").clicked() {
                app.save(false);
            }
            if ui.button("Open").clicked() {
                app.open_project();
            }
            if pill(ui, app.manual.is_some(), "Manual", ACCENT, 70.0).on_hover_text("How everything works (F1)").clicked() {
                if app.manual.is_some() {
                    app.manual = None;
                } else {
                    app.open_manual(crate::manual::Page::Start);
                }
            }
            if ui.button("New").clicked() {
                app.new_project();
            }
        });
    });
}

fn status_bar(app: &mut GrooveApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let audio = app
            .audio
            .as_ref()
            .filter(|a| !a.failed())
            .map(|a| format!("{}  ·  {} Hz  ·  ~{:.0} ms", a.device, a.sample_rate, a.latency_ms()));
        match audio {
            Some(text) => {
                ui.label(RichText::new(text).color(TEXT_DIM));
            }
            None => {
                let err = app.audio_error.clone().unwrap_or_else(|| "the audio device stopped".into());
                ui.colored_label(RED, format!("No sound: {err}"));
                if ui.button("Restart audio").clicked() {
                    app.restart_audio();
                }
            }
        }
        ui.separator();
        let device = match (app.link.name(), app.link.preferred()) {
            (Some(name), _) => RichText::new(format!("{name} connected")).color(GREEN),
            (None, Some(p)) => RichText::new(format!("{p}: not connected")).color(TEXT_DIM),
            (None, None) => RichText::new("No controller connected").color(TEXT_DIM),
        };
        ui.menu_button(device, |ui| device_menu(app, ui))
            .response
            .on_hover_text("Choose which MIDI controller to use");
        if let Some(e) = app.link.error.clone() {
            ui.colored_label(AMBER, e);
        }
        let setup = if app.profile.is_some() {
            Button::new("Set up controller again")
        } else {
            Button::new(RichText::new("Set up controller").color(AMBER).strong())
        };
        if ui.add(setup).clicked() {
            app.start_wizard();
        }
        ui.toggle_value(&mut app.show_monitor, "MIDI monitor");
        if let Some((msg, at)) = &app.toast
            && at.elapsed().as_secs() < 6
        {
            let msg = msg.clone();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(msg).color(AMBER));
            });
        }
    });
}

/// Status bar menu: which MIDI device to use, and its lights.
fn device_menu(app: &mut GrooveApp, ui: &mut egui::Ui) {
    ui.set_min_width(260.0);
    ui.label(RichText::new("MIDI controller").strong());
    let preferred = app.link.preferred().map(str::to_string);
    if ui.radio(preferred.is_none(), "Automatic (finds a Pioneer DDJ)").clicked() {
        if preferred.is_some() {
            app.choose_device(None);
        }
        ui.close();
    }
    let ports = app.link.ports().to_vec();
    if ports.is_empty() {
        ui.label(RichText::new("No MIDI devices found. Plug one in and wait a moment.").color(TEXT_DIM));
    }
    for p in ports {
        let on = preferred.as_deref() == Some(p.as_str());
        if ui.radio(on, p.as_str()).clicked() {
            if !on {
                app.choose_device(Some(p));
            }
            ui.close();
        }
    }
    if let Some(on) = app.profile.as_ref().map(|p| p.device.lights_on()) {
        ui.separator();
        let mut lights = on;
        if ui
            .checkbox(&mut lights, "Light up pads and buttons")
            .on_hover_text("Turn off if your controller's lights flicker or show the wrong things")
            .changed()
        {
            app.set_lights(lights);
        }
    }
    ui.separator();
    ui.label(RichText::new("Tip: right-click any knob or button in the app to link it to your controller.").small().color(TEXT_DIM));
}

/// Right-click menu on anything a controller knob or button can be linked to.
pub fn learn_menu(app: &mut GrooveApp, resp: &egui::Response, target: &str, label: &str, button: bool) {
    resp.context_menu(|ui| {
        ui.label(RichText::new(label).strong());
        let what = if button { "press a button" } else { "turn a knob or move a fader" };
        if ui.button("Learn from controller").on_hover_text(format!("Then {what} on your controller")).clicked() {
            app.start_learn(target, label, button);
            ui.close();
        }
        if app.is_learned(target) && ui.button("Forget controller link").clicked() {
            app.forget_learn(target);
            ui.close();
        }
    });
}

/// Shown while waiting for a control to link.
fn learn_banner(app: &mut GrooveApp, ui: &mut egui::Ui, now: f64) {
    let Some(l) = &app.learning else { return };
    let what = if l.button { "Press the button" } else { "Turn the knob or move the fader" };
    let text = format!("{what} on your controller to link it to {}", l.label);
    let glow = ((now * 3.0).sin() * 0.5 + 0.5) as f32;
    let mut cancel = false;
    Frame::new()
        .fill(mix(Color32::from_rgb(28, 40, 70), ACCENT, 0.15 + glow * 0.15))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("LEARN").strong().color(ACCENT));
                ui.label(RichText::new(text).color(Color32::WHITE));
                cancel = ui.button("Cancel").clicked();
            });
        });
    if cancel || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        app.cancel_learn();
    }
    ui.add_space(8.0);
}

// ---- main view: grid + sound designer ----------------------------------------

fn main_view(app: &mut GrooveApp, ui: &mut egui::Ui, now: f64) {
    learn_banner(app, ui, now);
    if app.profile.is_none() && app.learning.is_none() {
        let name = app.link.name().unwrap_or("controller").to_string();
        Frame::new().fill(Color32::from_rgb(52, 40, 18)).corner_radius(10).inner_margin(Margin::symmetric(12, 8)).show(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Your {name} isn't set up yet.")).color(AMBER).strong());
                    ui.label("A few minutes: the app learns its buttons, pads and knobs.");
                    if ui.button("Set up controller").clicked() {
                        app.start_wizard();
                    }
                });
            },
        );
        ui.add_space(8.0);
    }

    let playing = app.playing();
    let playing_pattern = app.audio.as_ref().map(|a| a.status.pattern()).unwrap_or(0);
    let shown = app.project.active_pattern;
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Pattern {}", pattern_name(shown))).size(20.0).strong());
        if playing && playing_pattern != shown {
            ui.label(RichText::new(format!("playing {} · switches at the next bar", pattern_name(playing_pattern))).color(AMBER));
        }
        if app.live {
            let blink = ((now * 4.0).sin() * 0.5 + 0.5) as f32;
            ui.label(RichText::new("LIVE PADS: hits are recorded").color(mix(RED, Color32::WHITE, blink * 0.4)).strong());
        }
    });
    ui.add_space(4.0);
    grid(app, ui, now);
    ui.add_space(6.0);
    step_editor(app, ui);
    ui.add_space(10.0);
    sound_designer(app, ui, now);

    if app.show_monitor {
        ui.add_space(8.0);
        Frame::new().fill(BG_SUNK).corner_radius(10).inner_margin(Margin::same(10)).show(ui, |ui| {
            ui.label(RichText::new("MIDI monitor").strong());
            egui::ScrollArea::vertical().id_salt("monitor").max_height(160.0).stick_to_bottom(true).show(ui, |ui| {
                for line in &app.monitor {
                    ui.label(RichText::new(line).monospace().small());
                }
            });
        });
    }
}

fn track_subtitle(app: &GrooveApp, t: usize) -> String {
    let s = app.project.sound(t);
    matching_preset(s.engine, &s.params)
        .map(str::to_string)
        .or_else(|| app.user_presets.iter().find(|u| u.matches(s.engine, &s.params)).map(|u| u.name.clone()))
        .unwrap_or_else(|| format!("{} (edited)", s.engine.name()))
}

fn grid(app: &mut GrooveApp, ui: &mut egui::Ui, now: f64) {
    let (playing, phase, playhead, playing_pattern) = app
        .audio
        .as_ref()
        .map(|a| (a.status.playing(), a.status.phase(), a.status.step(), a.status.pattern()))
        .unwrap_or((false, 0.0, 0, 0));
    let shown = app.project.active_pattern;
    let follow = playing && playing_pattern == shown;

    let name_w = 158.0;
    let toggle_w = 24.0;
    let meter_w = 6.0;
    let gap = 4.0;
    let row_h = 36.0;
    let header_h = 18.0;
    let lead = name_w + 2.0 * (toggle_w + gap) + meter_w + 2.0 * gap;
    let cell = ((ui.available_width() - lead - 16.0 * gap) / STEPS as f32).clamp(22.0, 66.0);
    let width = lead + STEPS as f32 * (cell + gap);
    let height = header_h + TRACKS as f32 * (row_h + gap);
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let x0 = area.left() + lead;
    let y0 = area.top() + header_h;
    let pitch = cell + gap;

    // Step numbers.
    {
        let p = ui.painter();
        for s in 0..STEPS {
            let x = x0 + s as f32 * pitch + cell * 0.5;
            let lit = follow && s == playhead;
            let color = if lit { Color32::WHITE } else if s % 4 == 0 { Color32::from_gray(200) } else { Color32::from_gray(96) };
            p.text(egui::pos2(x, area.top() + 2.0), Align2::CENTER_TOP, (s + 1).to_string(), FontId::monospace(11.0), color);
        }
        // Smooth playhead glow behind the cells.
        if follow {
            let px = x0 + phase * pitch - gap * 0.5;
            let r = Rect::from_min_size(egui::pos2(px, y0 - 3.0), vec2(cell + gap, TRACKS as f32 * (row_h + gap) + 2.0));
            p.rect_filled(r, 10.0, Color32::from_white_alpha(10));
            p.rect_filled(r.shrink2(vec2(cell * 0.35, 0.0)), 6.0, Color32::from_white_alpha(8));
        }
    }

    for t in 0..TRACKS {
        let y = y0 + t as f32 * (row_h + gap);
        let color = TRACK_COLORS[t];
        let flash = app.motion.flash(t, now, 0.25);
        let selected = app.selected == t;
        let sel_anim = ui.ctx().animate_bool_with_time(Id::unique(("track_sel", t)), selected, 0.2);

        // Track name pill.
        let name_rect = Rect::from_min_size(egui::pos2(area.left(), y), vec2(name_w, row_h));
        let resp = ui.interact(name_rect, Id::unique(("track_name", t)), Sense::click());
        {
            let p = ui.painter();
            let hover = if resp.hovered() { 0.25 } else { 0.0 };
            let fill = mix(mix(BG_CARD, Color32::from_rgb(40, 44, 56), hover), color, sel_anim * 0.92);
            p.rect_filled(name_rect, 9.0, fill);
            let led_c = egui::pos2(name_rect.left() + 13.0, name_rect.center().y);
            p.circle_filled(led_c, 8.0 * flash + 1.0, color.gamma_multiply(0.35 * flash));
            p.circle_filled(led_c, 4.0, mix(color.gamma_multiply(0.35), Color32::WHITE, flash));
            let text_c = mix(color, Color32::from_rgb(12, 12, 16), sel_anim);
            p.text(egui::pos2(name_rect.left() + 26.0, name_rect.top() + 4.0), Align2::LEFT_TOP, TrackKind::ALL[t].name(), FontId::proportional(14.0), text_c);
            let sub_c = mix(TEXT_DIM, Color32::from_rgb(30, 30, 36), sel_anim);
            p.text(
                egui::pos2(name_rect.left() + 26.0, name_rect.bottom() - 4.0),
                Align2::LEFT_BOTTOM,
                track_subtitle(app, t),
                FontId::proportional(10.0),
                sub_c,
            );
        }
        if resp.clicked() {
            app.select_track(t);
        }
        let name = TrackKind::ALL[t].name();
        learn_menu(app, &resp, &format!("track.{t}"), &format!("Select {name}"), true);

        // Mute / solo.
        let mx = area.left() + name_w + gap;
        let mute_rect = Rect::from_min_size(egui::pos2(mx, y), vec2(toggle_w, row_h));
        let solo_rect = Rect::from_min_size(egui::pos2(mx + toggle_w + gap, y), vec2(toggle_w, row_h));
        let muted = app.project.mutes[t];
        let mresp = mini_toggle(ui, mute_rect, Id::unique(("mute", t)), muted, "M", AMBER).on_hover_text("Mute");
        if mresp.clicked() {
            app.project.mutes[t] = !muted;
        }
        learn_menu(app, &mresp, &format!("mute.{t}"), &format!("Mute {name}"), true);
        let solo = app.project.solos[t];
        let sresp = mini_toggle(ui, solo_rect, Id::unique(("solo", t)), solo, "S", ACCENT).on_hover_text("Solo");
        if sresp.clicked() {
            app.project.solos[t] = !solo;
        }
        learn_menu(app, &sresp, &format!("solo.{t}"), &format!("Solo {name}"), true);
        let meter_rect =
            Rect::from_min_size(egui::pos2(mx + 2.0 * (toggle_w + gap), y + 2.0), vec2(meter_w, row_h - 4.0));
        vmeter(ui.painter(), meter_rect, (app.motion.meters[t] * 1.3).min(1.0));

        // Steps.
        let pitched = app.project.sound(t).engine.is_pitched();
        for s in 0..STEPS {
            let rect = Rect::from_min_size(egui::pos2(x0 + s as f32 * pitch, y), vec2(cell, row_h));
            let resp = ui.interact(rect, Id::unique(("cell", t, s)), Sense::click());
            let step = app.project.patterns[shown].steps[t][s];
            let hit = if follow && playhead == s && step.on { flash } else { 0.0 };
            let p = ui.painter();
            let base = if (s / 4) % 2 == 0 { Color32::from_rgb(28, 31, 40) } else { Color32::from_rgb(36, 39, 50) };
            if hit > 0.01 {
                p.rect_filled(rect.expand(4.0 * hit), 10.0, color.gamma_multiply(0.35 * hit));
            }
            let fill = if step.on {
                let k = 0.45 + 0.55 * f32::from(step.velocity) / 127.0;
                mix(mix(base, color, k), Color32::WHITE, hit * 0.55)
            } else {
                base
            };
            let r = rect.expand(1.5 * hit);
            p.rect_filled(r, 7.0, fill);
            if step.on {
                // Soft top highlight for a little depth.
                let top = Rect::from_min_size(r.min, vec2(r.width(), r.height() * 0.4));
                p.rect_filled(top, 7.0, Color32::from_white_alpha(14));
            }
            if resp.hovered() {
                p.rect_stroke(r, 7.0, Stroke::new(1.0, Color32::from_white_alpha(90)), StrokeKind::Inside);
            }
            if selected && app.focus == Some(s) {
                focus_ring(p, r.shrink(2.0), Color32::from_rgb(255, 235, 120));
            }
            if pitched && step.on && cell >= 30.0 {
                p.text(r.center(), Align2::CENTER_CENTER, note_name(step.note), FontId::proportional(11.0), Color32::from_rgb(14, 14, 18));
            }
            if resp.clicked() {
                app.toggle_step(t, s);
            }
            if resp.secondary_clicked() {
                app.selected = t;
                app.focus = Some(s);
            }
        }
    }
}

fn step_editor(app: &mut GrooveApp, ui: &mut egui::Ui) {
    let sel = app.selected;
    let Some(f) = app.focus else {
        ui.label(
            RichText::new(
                "Click a step to switch it on or off · right-click to edit it · click a track name to shape its sound below · space = play",
            )
            .color(TEXT_DIM),
        );
        return;
    };
    let pitched = app.sound().engine.is_pitched();
    let mut preview = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} · step {}", TrackKind::ALL[sel].name(), f + 1)).strong().color(TRACK_COLORS[sel]));
        let p = app.project.active_pattern;
        let step = &mut app.project.patterns[p].steps[sel][f];
        ui.checkbox(&mut step.on, "On");
        let mut vel = i32::from(step.velocity);
        if ui.add(egui::Slider::new(&mut vel, 1..=127).text("Velocity (110+ = accent)")).changed() {
            step.velocity = vel as u8;
        }
        if pitched {
            ui.separator();
            if ui.small_button("Oct -").clicked() {
                step.note = step.note.saturating_sub(12).max(24);
            }
            if ui.small_button("-").clicked() {
                step.note = step.note.saturating_sub(1).max(24);
            }
            ui.label(RichText::new(note_name(step.note)).monospace().size(16.0).strong());
            if ui.small_button("+").clicked() {
                step.note = (step.note + 1).min(84);
            }
            if ui.small_button("Oct +").clicked() {
                step.note = (step.note + 12).min(84);
            }
        }
        let (velocity, note) = (step.velocity, step.note);
        if ui.small_button("Play").clicked() {
            preview = Some((velocity, note));
        }
    });
    if let Some((velocity, note)) = preview {
        app.preview(sel, velocity, note);
    }
}

fn group_frame<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new()
        .fill(BG_SUNK)
        .corner_radius(10)
        .stroke(Stroke::new(1.0, Color32::from_rgb(32, 35, 45)))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title.to_uppercase()).size(10.0).color(TEXT_DIM).strong());
                add(ui)
            })
            .inner
        })
        .inner
}

/// Width of one knob plus spacing, used to wrap parameter groups into rows.
const KNOB_PITCH: f32 = 68.0;
const ENVELOPE_GRAPH_W: f32 = 150.0;

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Params(&'static str),
    Track,
}

/// The knob index the right jog points at, clamped to this track's knobs.
fn jog_focus(app: &GrooveApp) -> usize {
    app.knob_focus.min(app.sound_knob_count() - 1)
}

/// Make a knob the jog target when used with the mouse; scroll to it when the jog moved there.
fn track_knob_response(app: &mut GrooveApp, resp: &egui::Response, index: usize) {
    if resp.clicked() || resp.drag_started() {
        app.knob_focus = index;
    }
    if app.knob_focus_moved && jog_focus(app) == index {
        resp.scroll_to_me(Some(Align::Center));
    }
}

fn param_group(app: &mut GrooveApp, ui: &mut egui::Ui, group: &'static str, now: f64) {
    let sel = app.selected;
    let color = TRACK_COLORS[sel];
    let engine = app.sound().engine;
    let specs = engine.params();
    let macros = engine.macros();
    let focus = jog_focus(app);
    group_frame(ui, group, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, spec) in specs.iter().enumerate().filter(|(_, s)| s.group == group) {
                let mut v = app.project.sound(sel).params[i];
                let badge = macros.iter().position(|m| *m == i).map(|slot| ["HI", "MID", "LOW"][slot]);
                let k = Knob::new(spec.name, spec.display(v), color)
                    .default(spec.default)
                    .steps(spec.choices().map(|c| c.len()))
                    .badge(badge)
                    .focused(focus == i);
                let resp = knob(ui, &mut v, k);
                if resp.changed() {
                    app.project.sound_mut(sel).params[i] = v;
                }
                track_knob_response(app, &resp, i);
                let label = format!("{} {}", TrackKind::ALL[sel].name(), spec.name);
                learn_menu(app, &resp, &format!("t{sel}.p{i}"), &label, false);
            }
            if engine == SoundEngine::Synth && group == "Envelope" {
                let p = &app.project.sound(sel).params;
                let val = |i: usize| specs[i].value(p[i]);
                let step_ms = 15_000.0 / app.project.bpm;
                let elapsed = ((now - app.motion.flash[sel]) * 1000.0) as f32;
                ui.add_space(6.0);
                envelope_graph(
                    ui,
                    vec2(ENVELOPE_GRAPH_W, 70.0),
                    val(sound::synth::ATTACK),
                    val(sound::synth::DECAY),
                    p[sound::synth::SUSTAIN],
                    val(sound::synth::RELEASE),
                    val(sound::synth::GATE) * step_ms,
                    color,
                    Some(elapsed),
                );
            }
        });
    });
}

/// Learn ids and names of the Track knobs, in order.
const TRACK_KNOB_FIELDS: [(&str, &str); TRACK_KNOBS] =
    [("level", "Level"), ("pan", "Pan"), ("drive", "Drive"), ("filter", "Filter"), ("delay", "Delay"), ("reverb", "Reverb")];

fn track_group(app: &mut GrooveApp, ui: &mut egui::Ui) {
    let color = TRACK_COLORS[app.selected];
    let base = app.sound().engine.params().len();
    let focus = jog_focus(app);
    group_frame(ui, "Track", |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for j in 0..TRACK_KNOBS {
                let s = app.sound_mut();
                let (k, value) = match j {
                    0 => (Knob::new("Level", pct(s.level), color).default(0.75), &mut s.level),
                    1 => (Knob::new("Pan", pan_text(s.pan), color).bipolar(), &mut s.pan),
                    2 => (Knob::new("Drive", pct(s.drive), color), &mut s.drive),
                    3 => (
                        Knob::new("Filter", bipolar_filter_text(s.filter), color).bipolar().badge(Some("CFX")),
                        &mut s.filter,
                    ),
                    4 => (Knob::new("Delay", pct(s.delay), color), &mut s.delay),
                    _ => (Knob::new("Reverb", pct(s.reverb), color), &mut s.reverb),
                };
                let resp = knob(ui, value, k.focused(focus == base + j));
                track_knob_response(app, &resp, base + j);
                let sel = app.selected;
                let (field, name) = TRACK_KNOB_FIELDS[j];
                let label = format!("{} {name}", TrackKind::ALL[sel].name());
                learn_menu(app, &resp, &format!("t{sel}.{field}"), &label, false);
            }
        });
    });
}

fn bipolar_filter_text(v: f32) -> String {
    let hz = |x: f32| if x >= 1000.0 { format!("{:.1}k", x / 1000.0) } else { format!("{x:.0}") };
    if v.abs() < 0.02 {
        "Off".into()
    } else if v < 0.0 {
        format!("LP {}", hz(20.0 * 1000f32.powf(1.0 + v)))
    } else {
        format!("HP {}", hz(20.0 * 1000f32.powf(v)))
    }
}

fn pan_text(v: f32) -> String {
    if v.abs() < 0.02 {
        "Center".into()
    } else if v < 0.0 {
        format!("L {:.0}", -v * 100.0)
    } else {
        format!("R {:.0}", v * 100.0)
    }
}

fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

/// Step through the factory presets of the current engine.
fn step_preset(app: &mut GrooveApp, dir: isize) {
    let s = *app.sound();
    let list: Vec<_> = presets_for(s.engine).collect();
    if list.is_empty() {
        return;
    }
    let current = matching_preset(s.engine, &s.params).and_then(|n| list.iter().position(|p| p.name == n));
    let next = match current {
        Some(i) => (i as isize + dir).rem_euclid(list.len() as isize) as usize,
        None if dir > 0 => 0,
        None => list.len() - 1,
    };
    app.load_params(list[next].params());
}

fn sound_designer(app: &mut GrooveApp, ui: &mut egui::Ui, now: f64) {
    let sel = app.selected;
    let color = TRACK_COLORS[sel];
    Frame::new()
        .fill(BG_CARD)
        .corner_radius(14)
        .stroke(Stroke::new(1.0, mix(LINE, color, 0.35)))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Header: track, engine, preset browser, actions.
            ui.horizontal(|ui| {
                ui.label(RichText::new(TrackKind::ALL[sel].name()).size(22.0).strong().color(color));
                let shown = app.project.active_pattern;
                ui.label(
                    RichText::new(format!(" PATTERN {} ", pattern_name(shown)))
                        .size(10.0)
                        .strong()
                        .color(Color32::from_rgb(12, 12, 16))
                        .background_color(ACCENT),
                )
                .on_hover_text("Each pattern has its own sounds. Edits here change only this pattern.");
                if ui
                    .small_button(format!("Copy sound to {}", pattern_name(1 - shown)))
                    .on_hover_text("Give the other pattern this exact sound for this track")
                    .clicked()
                {
                    app.copy_sound_to_other_pattern();
                }
                ui.add_space(6.0);
                let mut engine = app.sound().engine;
                egui::ComboBox::from_id_salt("engine").selected_text(engine.name()).width(150.0).show_ui(ui, |ui| {
                    for e in SoundEngine::ALL {
                        ui.selectable_value(&mut engine, e, e.name());
                    }
                });
                if engine != app.sound().engine {
                    app.set_engine(engine);
                }

                if ui.small_button("<").on_hover_text("Previous preset").clicked() {
                    step_preset(app, -1);
                }
                let s = *app.sound();
                let current = track_subtitle(app, sel);
                let mut chosen: Option<[f32; MAX_PARAMS]> = None;
                egui::ComboBox::from_id_salt("preset").selected_text(current).width(180.0).show_ui(ui, |ui| {
                    ui.label(RichText::new("FACTORY").size(10.0).color(TEXT_DIM));
                    let matching = matching_preset(s.engine, &s.params);
                    for p in presets_for(s.engine) {
                        if ui.selectable_label(matching == Some(p.name), p.name).clicked() {
                            chosen = Some(p.params());
                        }
                    }
                    let mine: Vec<_> = app.user_presets.iter().filter(|u| u.engine == s.engine).collect();
                    if !mine.is_empty() {
                        ui.separator();
                        ui.label(RichText::new("MY PRESETS").size(10.0).color(TEXT_DIM));
                        for u in mine {
                            if ui.selectable_label(u.matches(s.engine, &s.params), &u.name).clicked() {
                                chosen = Some(u.to_params());
                            }
                        }
                    }
                });
                if let Some(p) = chosen {
                    app.load_params(p);
                }
                if ui.small_button(">").on_hover_text("Next preset").clicked() {
                    step_preset(app, 1);
                }
                ui.add_space(6.0);
                if ui.button("Randomize").on_hover_text("New random settings around the defaults").clicked() {
                    app.randomize_sound();
                }
                if ui.button("Init").on_hover_text("Back to the engine's default settings").clicked() {
                    app.init_sound();
                }
                if ui.button("Save preset").clicked() {
                    app.preset_dialog = Some(String::new());
                }
                if ui.button("Preview").clicked() {
                    app.preview_selected();
                }
            });
            ui.add_space(4.0);
            // Which knob the right jog wheel is on.
            ui.horizontal(|ui| {
                let (name, value) = app.focused_knob_text();
                let tag = RichText::new(" RIGHT JOG ").size(10.0).strong().color(Color32::from_rgb(12, 12, 16)).background_color(color);
                ui.label(tag);
                ui.label(RichText::new(name).strong().color(Color32::WHITE));
                ui.label(RichText::new(value).color(color));
                ui.label(
                    RichText::new("turn the ring to choose a knob · touch the top and turn to change it · SHIFT + turn: step note")
                        .size(11.0)
                        .color(TEXT_DIM),
                );
            });
            ui.add_space(6.0);

            // Engine parameter groups plus the track's mixer strip, wrapped into
            // rows by their known widths (egui can't measure frames in advance).
            let engine = app.sound().engine;
            let specs = engine.params();
            let mut blocks: Vec<Block> = Vec::new();
            for s in specs {
                if !blocks.contains(&Block::Params(s.group)) {
                    blocks.push(Block::Params(s.group));
                }
            }
            blocks.push(Block::Track);
            let width_of = |b: &Block| match b {
                Block::Params(g) => {
                    let n = specs.iter().filter(|s| s.group == *g).count() as f32;
                    let graph = if engine == SoundEngine::Synth && *g == "Envelope" { ENVELOPE_GRAPH_W + 8.0 } else { 0.0 };
                    n * KNOB_PITCH + graph + 24.0
                }
                Block::Track => 6.0 * KNOB_PITCH + 24.0,
            };
            let avail = ui.available_width();
            let mut rows: Vec<Vec<Block>> = vec![Vec::new()];
            let mut used = 0.0;
            for b in blocks {
                let w = width_of(&b);
                if used + w > avail && !rows.last().is_some_and(Vec::is_empty) {
                    rows.push(Vec::new());
                    used = 0.0;
                }
                used += w + 8.0;
                if let Some(row) = rows.last_mut() {
                    row.push(b);
                }
            }
            for row in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for b in row {
                        match b {
                            Block::Params(g) => param_group(app, ui, g, now),
                            Block::Track => track_group(app, ui),
                        }
                    }
                });
                ui.add_space(4.0);
            }
        });
    // The scroll-to request has been handed to the focused knob.
    app.knob_focus_moved = false;
}

// ---- master panel --------------------------------------------------------------

fn master_panel(app: &mut GrooveApp, ui: &mut egui::Ui) {
    let section = |ui: &mut egui::Ui, title: &str| {
        ui.add_space(4.0);
        ui.label(RichText::new(title).size(11.0).color(TEXT_DIM).strong());
    };
    ui.label(RichText::new("MASTER").size(18.0).strong());
    ui.add_space(4.0);

    // Output meters.
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let half = rect.height() / 2.0 - 1.0;
    let p = ui.painter();
    hmeter(p, Rect::from_min_size(rect.min, vec2(rect.width(), half)), app.motion.out[0]);
    hmeter(p, Rect::from_min_size(rect.min + vec2(0.0, half + 2.0), vec2(rect.width(), half)), app.motion.out[1]);
    ui.add_space(6.0);

    let mut links: Vec<(egui::Response, &str, &str)> = Vec::new();
    let m = &mut app.project.master;
    let c = ACCENT;
    section(ui, "OUTPUT");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (vol, drive, filt) = (m.volume, m.drive, m.filter);
        links.push((knob(ui, &mut m.volume, Knob::new("Volume", pct(vol), c).default(0.8)), "master.volume", "Master volume"));
        links.push((knob(ui, &mut m.drive, Knob::new("Drive", pct(drive), c).badge(Some("LOW 2"))), "master.drive", "Master drive"));
        links.push((knob(ui, &mut m.filter, Knob::new("Filter", bipolar_filter_text(filt), c).bipolar().badge(Some("CFX 2"))), "master.filter", "Master filter"));
        let drums = m.drums;
        links.push((knob(ui, &mut m.drums, Knob::new("Drums", pct(drums), c).default(0.9).badge(Some("FADER 1"))), "master.drums", "Drums level"));
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let synths = m.synths;
        links.push((knob(ui, &mut m.synths, Knob::new("Synths", pct(synths), c).default(0.85).badge(Some("FADER 2"))), "master.synths", "Synths level"));
    });
    section(ui, "DELAY");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let n = sound::DELAY_TIME_NAMES.len();
        let time_text = sound::DELAY_TIME_NAMES[sound::choice_index(m.delay_time, n)].to_string();
        links.push((knob(ui, &mut m.delay_time, Knob::new("Time", time_text, c).steps(Some(n)).default(sound::ch(2, 6))), "master.delay_time", "Delay time"));
        let (fb, tone, lvl) = (m.delay_feedback, m.delay_tone, m.delay_level);
        links.push((knob(ui, &mut m.delay_feedback, Knob::new("Feedback", pct(fb), c).default(0.45)), "master.delay_feedback", "Delay feedback"));
        links.push((knob(ui, &mut m.delay_tone, Knob::new("Tone", pct(tone), c).default(0.55)), "master.delay_tone", "Delay tone"));
        links.push((knob(ui, &mut m.delay_level, Knob::new("Level", pct(lvl), c).default(0.6).badge(Some("HI 2"))), "master.delay_level", "Delay level"));
    });
    section(ui, "REVERB");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (size, damp, lvl) = (m.reverb_size, m.reverb_damp, m.reverb_level);
        links.push((knob(ui, &mut m.reverb_size, Knob::new("Size", pct(size), c).default(0.6)), "master.reverb_size", "Reverb size"));
        links.push((knob(ui, &mut m.reverb_damp, Knob::new("Damp", pct(damp), c).default(0.5)), "master.reverb_damp", "Reverb damp"));
        links.push((knob(ui, &mut m.reverb_level, Knob::new("Level", pct(lvl), c).default(0.6).badge(Some("MID 2"))), "master.reverb_level", "Reverb level"));
    });
    for (resp, id, label) in links {
        learn_menu(app, &resp, id, label, false);
    }

    ui.add_space(8.0);
    if pill(ui, false, "What the DDJ-200 controls do", ACCENT, ui.available_width())
        .on_hover_text("Open the manual with a picture of the controller (F1)")
        .clicked()
    {
        app.open_manual(crate::manual::Page::Controller);
    }
    if app.live {
        ui.add_space(6.0);
        let notes: Vec<String> = LIVE_NOTES.iter().map(|n| note_name(*n)).collect();
        ui.label(
            RichText::new(format!(
                "Live pads: left pads 1-8 play the 8 tracks; right pads play notes {} on the selected synth (or the bass).",
                notes.join(" ")
            ))
            .small()
            .color(AMBER),
        );
    }
}

// ---- dialogs and setup ---------------------------------------------------------

fn preset_dialog(app: &mut GrooveApp, ctx: &egui::Context) {
    let Some(mut name) = app.preset_dialog.take() else { return };
    let engine = app.sound().engine;
    let mut save = false;
    let mut cancel = false;
    egui::Window::new("Save preset")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(format!("Save the current {} sound as:", engine.name()));
            let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("My preset").desired_width(240.0));
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(!name.trim().is_empty(), Button::new("Save")).clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if save && !name.trim().is_empty() {
        app.save_user_preset(&name);
    } else if !cancel {
        app.preset_dialog = Some(name);
    }
}

#[derive(Clone, Copy)]
enum WizardAction {
    Back,
    Skip,
    Cancel,
    Finish,
}

fn wizard_view(app: &mut GrooveApp, ui: &mut egui::Ui) {
    let connected = app.link.connected();
    let mut action = None;
    if let Some(w) = &app.wizard {
        let (i, n) = w.progress();
        Frame::new().fill(BG_CARD).corner_radius(14).inner_margin(Margin::same(20)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Set up {}", w.profile.device.input_port)).size(26.0).strong());
            ui.label(
                RichText::new(
                    "The app learns what each control sends. Do what each step says; it moves on by itself. \
                     Skip anything your controller doesn't have.",
                )
                .color(TEXT_DIM),
            );
            ui.add_space(10.0);
            ui.add(egui::ProgressBar::new(i as f32 / n.max(1) as f32).fill(ACCENT).text(format!("{i} of {n}")));
            ui.add_space(24.0);
            if !connected {
                ui.label(RichText::new("Waiting for the controller. Plug it in, or choose it in the status bar.").size(18.0).color(AMBER));
                ui.add_space(8.0);
            }
            if let Some(spec) = w.current() {
                ui.label(RichText::new(spec.label.clone()).size(34.0).strong().color(Color32::WHITE));
                ui.add_space(6.0);
                ui.label(RichText::new(spec.how).size(18.0));
                ui.add_space(10.0);
                if w.is_listening() {
                    ui.label(RichText::new("Got it. Keep going until you're done...").color(GREEN).size(16.0));
                } else {
                    ui.label(RichText::new("Waiting for you to use the control...").color(TEXT_DIM).size(16.0));
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(i > 0, Button::new("< Back")).clicked() {
                        action = Some(WizardAction::Back);
                    }
                    if ui.button("Skip this control").clicked() {
                        action = Some(WizardAction::Skip);
                    }
                    if ui.button("Cancel").clicked() {
                        action = Some(WizardAction::Cancel);
                    }
                    if w.mapped_count() > 0
                        && pill(ui, false, "Finish now", GREEN, 110.0)
                            .on_hover_text("Save what's learned so far. Link anything else later: right-click a knob or button.")
                            .clicked()
                    {
                        action = Some(WizardAction::Finish);
                    }
                });
                if w.generic {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "Small controller? Set up what you have, then press Finish now. \
                             Any knob or button in the app can be linked later: right-click it.",
                        )
                        .color(TEXT_DIM),
                    );
                }
            } else {
                ui.label(RichText::new("All done!").size(34.0).strong().color(GREEN));
                ui.label(format!("{} controls learned.", w.mapped_count()));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if pill(ui, true, "Save and start making beats", GREEN, 220.0).clicked() {
                        action = Some(WizardAction::Finish);
                    }
                    if ui.button("< Back").clicked() {
                        action = Some(WizardAction::Back);
                    }
                    if ui.button("Cancel").clicked() {
                        action = Some(WizardAction::Cancel);
                    }
                });
            }
            if let Some(r) = &w.last_result {
                ui.add_space(16.0);
                ui.label(RichText::new(format!("Last: {r}")).color(TEXT_DIM));
            }
        });
    }
    match action {
        Some(WizardAction::Back) => {
            if let Some(w) = &mut app.wizard {
                w.back();
            }
        }
        Some(WizardAction::Skip) => {
            if let Some(w) = &mut app.wizard {
                w.skip();
            }
        }
        Some(WizardAction::Cancel) => app.cancel_wizard(),
        Some(WizardAction::Finish) => app.finish_wizard(),
        None => {}
    }
}

