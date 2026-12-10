mod app;
mod domain;
mod invoice;
mod pdf;
mod shell;
mod store;
mod ui;

use shell::AppShell;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 768.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Bill Manager",
        options,
        Box::new(|_cc| Ok(Box::new(AppShell::new()))),
    )
}
