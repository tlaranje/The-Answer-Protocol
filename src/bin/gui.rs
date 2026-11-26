use ft_tap::gui::state::App;
use ft_tap::gui::theme::apply_theme;

fn main() {
    // Window + GUI
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_min_inner_size([1000.0, 700.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "TAP - The Answer Protocol",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    );
}
