use crate::gui::state::{App, ChatTab};
use crate::gui::theme::*;
use eframe::egui::{
    Align, Align2, Color32, FontId, Layout, RichText, ScrollArea, Sense, Ui, Vec2, vec2,
};

impl App {
    fn render_logs_panel(&mut self, ui: &mut Ui, width: f32, height: f32) {
        let p_size = Vec2::new(width / 2.0 - 27.0, height);
        let opt = PanelOptions {
            width: Some(p_size.x),
            height: Some(p_size.y),
            ..Default::default()
        };
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            render_section_title(ui, "PROTOCOL LOGS");
            create_panel_frame(ui, opt, |ui| {
                ui.set_min_height(160.0);

                ScrollArea::vertical()
                    .id_salt("logs_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.log.is_empty() {
                            ui.label(
                                RichText::new("(empty)")
                                    .color(TEXT_SECONDARY_MUTED)
                                    .italics(),
                            );
                        }
                        for line in &self.log {
                            let color = if line.starts_with("C:") {
                                Color32::from_rgb(120, 180, 255)
                            } else if line.starts_with("S:") {
                                Color32::from_rgb(150, 220, 150)
                            } else {
                                PROTOCOL_LOG_TEXT
                            };

                            ui.label(
                                RichText::new(line)
                                    .monospace()
                                    .color(color)
                                    .small()
                                    .size(15.0),
                            );
                        }
                    });
            });
        });
    }

    fn render_chat_panel(&mut self, ui: &mut Ui, width: f32, height: f32) {
        let p_size = Vec2::new(width / 2.0 - 17.0, height);
        let opt = PanelOptions {
            width: Some(p_size.x),
            height: Some(p_size.y),
            ..Default::default()
        };
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            render_section_title(ui, "CHAT");
            create_panel_frame(ui, opt, |ui| {
                ui.set_min_height(260.0);
                let messages: &[String] = match self.chat_tab {
                    ChatTab::Global => &self.chat_global,
                    ChatTab::Room => self
                        .room_chat_history
                        .get(&self.room_id)
                        .map(Vec::as_slice)
                        .unwrap_or_default(),
                    ChatTab::Group => &self.chat_group,
                };

                ScrollArea::vertical()
                    .id_salt("chat_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if messages.is_empty() {
                            ui.label(
                                RichText::new("No messages yet.")
                                    .color(TEXT_SECONDARY_MUTED)
                                    .italics()
                                    .size(15.0),
                            );
                        }
                        for line in messages {
                            ui.label(RichText::new(line).color(TEXT_PRIMARY).size(15.0));
                        }
                    });
            });
        });
    }

    pub fn render_left_panel(&mut self, ui: &mut Ui, width: f32, height: f32) {
        let size = Vec2::new(width, height);

        let tabs_reserve = 40.0;
        let inner_h = (height - tabs_reserve - 45.0).max(150.0);

        let opt = PanelOptions {
            width: Some(size.x),
            height: Some(size.y),
            outer_margin_x: Some(0),
            outer_margin_y: Some(0),
            ..Default::default()
        };

        ui.vertical(|ui| {
            create_panel_frame(ui, opt, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.chat_tab, ChatTab::Global, "🌐 Global");
                        ui.selectable_value(&mut self.chat_tab, ChatTab::Room, "🏠 Room");
                        ui.selectable_value(&mut self.chat_tab, ChatTab::Group, "🛡 Group");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.render_hp_bar(ui);
                        });
                    });

                    ui.horizontal(|ui| {
                        self.render_chat_panel(ui, width, inner_h);
                        ui.add_space(5.0);
                        self.render_logs_panel(ui, width, inner_h);
                    })
                });
            });
        });
    }

    pub fn render_hp_bar(&mut self, ui: &mut Ui) {
        if let Some(hp) = self.hp {
            let max = self.max_hp.unwrap_or(100).max(1);
            let frac = (hp as f32 / max as f32).clamp(0.0, 1.0);

            let bar_color = if frac <= 0.25 {
                STATUS_DANGER
            } else if frac <= 0.5 {
                ACCENT_HIGHLIGHT
            } else {
                STATUS_SUCCESS
            };

            let bar_width = 150.0;
            let bar_height = 22.0;

            let (rect, _) = ui.allocate_exact_size(vec2(bar_width, bar_height), Sense::hover());

            let rounding = 4.0;

            ui.painter()
                .rect_filled(rect, rounding, Color32::from_gray(40));

            if frac > 0.0 {
                let mut fill_rect = rect;
                fill_rect.set_width(rect.width() * frac);
                ui.painter().rect_filled(fill_rect, rounding, bar_color);
            }

            let center = rect.center();
            let font = FontId::proportional(13.0);
            let label = format!("{hp} / {max}");

            ui.painter()
                .text(center, Align2::CENTER_CENTER, &label, font, Color32::BLACK);
        }
    }
}
