// JRCNEXUS Desktop — ponto de entrada.
// Stack: Rust + egui/eframe 0.32 (mesma base do ManagerPro Desktop), nativo via winit/glow.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

mod app;
mod model;
mod theme;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("JRCNEXUS Desktop"),
        ..Default::default()
    };

    eframe::run_native(
        "JRCNEXUS Desktop",
        options,
        Box::new(|cc| Ok(Box::new(app::JrcNexusApp::new(cc)))),
    )
}
