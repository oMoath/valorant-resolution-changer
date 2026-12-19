// Release builds are GUI-only: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use valorant_resolution_changer::{APP_NAME, app::ResolutionChangerApp, icon, win};

const WINDOW_SIZE: [f32; 2] = [500.0, 760.0];

fn main() -> eframe::Result {
    if !win::enforce_single_instance() {
        return Ok(());
    }

    let icon_size = 64;
    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id("valorant-resolution-changer")
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size([460.0, 640.0])
        .with_maximize_button(false)
        .with_icon(egui::IconData {
            rgba: icon::render(icon_size),
            width: icon_size,
            height: icon_size,
        });

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(ResolutionChangerApp::new(cc)))),
    )
}
