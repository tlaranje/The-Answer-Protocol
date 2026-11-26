use eframe::egui::{
    Align, Button, Color32, FontId, Label, Layout, RichText, TextEdit, Ui, UiBuilder, vec2,
};

use crate::gui::state::App;
use crate::gui::theme::*;

impl App {
    fn render_left_part(&mut self, ui: &mut Ui) {
        let input_boxs_size = (100.0, 25.0);
        let font_size = 15.0;
        let label_width = 32.0;

        if !self.connected {
            ui.add_sized(
                [label_width, input_boxs_size.1],
                Label::new(
                    RichText::new("IP:")
                        .size(font_size)
                        .color(TEXT_SECONDARY_MUTED),
                ),
            );
            ui.add_space(5.0);
            ui.add_enabled_ui(!self.connected, |ui| {
                ui.add_sized(
                    [input_boxs_size.0, input_boxs_size.1],
                    TextEdit::singleline(&mut self.server_addr)
                        .vertical_align(Align::Center)
                        .font(FontId::proportional(font_size - 2.0))
                        .hint_text("Server IP:PORT"),
                );
            });

            ui.add_space(10.0);

            ui.add_sized(
                [label_width, input_boxs_size.1],
                Label::new(
                    RichText::new("User:")
                        .size(font_size)
                        .color(TEXT_SECONDARY_MUTED),
                ),
            );
            ui.add_space(5.0);
            ui.add_enabled_ui(!self.connected, |ui| {
                ui.add_sized(
                    [input_boxs_size.0, input_boxs_size.1],
                    TextEdit::singleline(&mut self.player_name)
                        .vertical_align(Align::Center)
                        .font(FontId::proportional(font_size - 2.0))
                        .hint_text("Username"),
                );
            });
        } else {
            ui.add_space(5.0);
            self.render_connection_status(ui);
        }
    }

    fn render_center_part(&mut self, ui: &mut Ui) {
        let button = if !self.connected {
            Button::new(
                RichText::new("CONNECT")
                    .color(Color32::BLACK)
                    .strong()
                    .size(14.0),
            )
            .fill(ACCENT_HIGHLIGHT)
        } else {
            Button::new(
                RichText::new("DISCONNECT")
                    .color(Color32::BLACK)
                    .strong()
                    .size(14.0),
            )
            .fill(STATUS_DANGER.gamma_multiply(0.9))
        };

        let response = ui.add_sized([110.0, 30.0], button);

        if response.clicked() {
            if !self.connected {
                self.connect_to_server();
            } else {
                self.disconnect_from_server();
            }
        }
    }

    fn render_connection_status(&self, ui: &mut Ui) {
        let status_color = if self.connected {
            STATUS_SUCCESS
        } else {
            TEXT_SECONDARY_MUTED
        };

        ui.label(
            RichText::new(&self.connect_status)
                .size(15.0)
                .color(status_color),
        );
    }

    fn render_player_counters(&self, ui: &mut Ui) {
        ui.add_space(5.0);
        ui.label(
            RichText::new(format!("Server: {}", self.server_players))
                .size(15.0)
                .color(TEXT_SECONDARY_MUTED),
        );

        ui.add_space(5.0);
        ui.separator();
        ui.add_space(5.0);

        ui.label(
            RichText::new(format!("Room: {}", self.room_players.len()))
                .size(15.0)
                .color(TEXT_SECONDARY_MUTED),
        );

        ui.add_space(5.0);
    }

    fn measure_center_width(&mut self, ui: &mut Ui) -> f32 {
        let max_rect = ui.max_rect();

        let mut child_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(max_rect)
                .layout(Layout::left_to_right(Align::Center))
                .invisible(),
        );

        self.render_center_part(&mut child_ui);

        child_ui.min_rect().width()
    }

    pub fn render_connection_bar(&mut self, ui: &mut Ui, p_width: f32) {
        let bg_width = ui.available_width() - 10.0;

        let bg_opt = PanelOptions {
            width: Some(bg_width),
            height: Some(45.0),
            inner_margin_x: Some(0),
            inner_margin_y: Some(0),
            outer_margin_x: Some(0),
            outer_margin_y: Some(0),
            ..Default::default()
        };

        ui.add_space(5.0);

        ui.horizontal(|ui| {
            ui.add_space(5.0);

            create_panel_frame(ui, bg_opt, |ui| {
                ui.horizontal(|ui| {
                    let opt = PanelOptions {
                        width: Some(p_width),
                        height: Some(45.0),
                        transparent: Some(true),
                        inner_margin_x: Some(4),
                        inner_margin_y: Some(5),
                        outer_margin_x: Some(3),
                        outer_margin_y: Some(0),
                        ..Default::default()
                    };

                    ui.spacing_mut().item_spacing.x = 1.0;

                    // Left
                    create_panel_frame(ui, opt, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            self.render_left_part(ui);
                        });
                    });

                    // Center
                    create_panel_frame(ui, opt, |ui| {
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), ui.available_height()),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let available = ui.available_width();
                                let content_width = self.measure_center_width(ui);
                                if available > content_width {
                                    ui.add_space((available - content_width) / 2.0);
                                }
                                self.render_center_part(ui);
                            },
                        );
                    });

                    // Right
                    create_panel_frame(ui, opt, |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.render_player_counters(ui);
                        });
                    });
                });
            });
        });
    }
}
