//! Techno Groovebox: make beats and basslines with a Pioneer DDJ-200.

// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod files;
mod icon;
mod manual;
mod midi;
mod presets;
mod snapshot;
mod ui;
mod widgets;
mod wizard;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Techno Groovebox")
            .with_inner_size([1480.0, 920.0])
            .with_min_inner_size([1100.0, 700.0])
            .with_icon(icon::app_icon()),
        ..Default::default()
    };
    eframe::run_native("Techno Groovebox", options, Box::new(|cc| Ok(Box::new(app::GrooveApp::new(cc)))))
}
