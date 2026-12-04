//! The StarVizion application: wires input, StarCalc, rendering, VR and the provider endpoint
//! together, and hosts the editor.

// WHY: a release build on Windows is a GUI app; without this, a console window opens beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
mod editor_view;
mod library_view;
mod shell;

use std::io::IsTerminal;

use app::StarVizionApp;

fn main() -> eframe::Result {
    install_logging();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "StarVizion starting");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("StarVizion")
            .with_inner_size([1400.0, 860.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "StarVizion",
        options,
        Box::new(|_creation| Ok(Box::new(StarVizionApp::default()))),
    )
}

/// Log lines go to the console (D19). The Output Log drawer shows them in a later slice.
fn install_logging() {
    let stderr_is_terminal = std::io::stderr().is_terminal();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .with_ansi(stderr_is_terminal)
        .init();
}
