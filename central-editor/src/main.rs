//! The editor of the competition hub: a window over the files the game reads its competitions and nations from.
//!
//! `model/` has everything that is done to the files and knows no window; `ui/` draws it.
#![windows_subsystem = "windows"]

mod hub;
mod model;
mod ui;

use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result {
    let capture = ui::capture::Capture::from_env();
    let viewport = ViewportBuilder::default().with_title("Central de Competições · Competition Hub").with_inner_size([1440.0, 900.0]).with_min_inner_size([1000.0, 640.0]);
    let viewport = match &capture {
        Some(c) => c.viewport(viewport),
        None => viewport,
    };
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("cm0102-hub-editor", options, Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, capture)))))
}
