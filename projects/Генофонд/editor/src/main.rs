// В готовой программе для Windows не нужно чёрное окно консоли.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("Генофонд").with_inner_size([1280.0, 800.0]).with_min_inner_size([420.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("genofond", options, Box::new(|cc| Ok(Box::new(genofond_editor::App::new(cc)))))
}
