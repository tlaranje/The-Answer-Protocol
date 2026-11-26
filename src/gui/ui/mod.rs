pub mod chat_input;
pub mod connection_bar;
pub mod logs_panel;
pub mod world_panel;

use eframe::egui::*;

use crate::gui::state::App;
use crate::gui::theme::*;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.update_from_network();

        if self.connected || self.connect_status.starts_with("Connecting as ") {
            ui.ctx().request_repaint();
        }

        let chat_bar_height = 50.0;

        let gap = 1.0;
        let total_w = ui.available_width();

        let panel_w_full = (total_w - gap * 2.0) / 3.0 - 9.0;
        let panel_w_half = (total_w - gap) / 2.0 - 7.5;

        if !self.connected {
            self.render_connection_bar(ui, panel_w_full);
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("TAP")
                        .color(ACCENT_HIGHLIGHT)
                        .size(110.0)
                        .strong(),
                );

                ui.label(
                    RichText::new("T H E   A N S W E R   P R O T O C O L")
                        .color(TEXT_SECONDARY_MUTED)
                        .size(14.0)
                        .strong(),
                );

                if self.connect_status != "Not connected" {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(&self.connect_status)
                            .color(STATUS_DANGER)
                            .size(16.0)
                            .strong(),
                    );
                }
            });
        } else {
            let panel_h = (ui.available_height() - chat_bar_height).max(500.0);
            let central_h = (panel_h - chat_bar_height * 1.3).max(500.0);

            self.render_connection_bar(ui, panel_w_full);
            ui.add_space(-3.0);
            ui.horizontal(|ui| {
                ui.add_space(5.0);
                ui.spacing_mut().item_spacing.x = 5.0;
                self.render_left_panel(ui, panel_w_half, central_h);
                ui.vertical(|ui| {
                    self.render_world_panel(ui, panel_w_half, ui.available_height().max(300.0));
                });
            });
            ui.add_space(-3.0);
            self.render_chat_input_bar(ui, Some(chat_bar_height));
        }
    }
}

impl App {
    pub fn render_status_text(&mut self, ctx: &Context) {
        if !self.status_text.0.is_empty() {
            if let Some(timer) = self.status_timer {
                if timer.elapsed().as_secs_f32() >= 5.0 {
                    self.status_text.0.clear();
                    self.status_timer = None;
                    return;
                }
            } else {
                self.status_timer = Some(std::time::Instant::now());
            }

            ctx.request_repaint();

            let frame = Frame::NONE
                .fill(PANEL_BACKGROUND)
                .stroke(Stroke::new(
                    1.0,
                    ACCENT_HIGHLIGHT_SECONDARY.gamma_multiply(0.5),
                ))
                .corner_radius(8.0)
                .inner_margin(12.0);

            Window::new("status_window")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .auto_sized()
                .anchor(self.status_text.3, self.status_text.4)
                .frame(frame)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(&self.status_text.0)
                            .color(self.status_text.2)
                            .size(self.status_text.1),
                    );
                });
        }
    }
}
