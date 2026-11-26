use eframe::egui::*;

use crate::gui::state::{App, ChatTab};
use crate::gui::theme::*;

impl App {
    fn render_chat_input(&mut self, ui: &mut Ui) -> Response {
        ui.add_sized(
            [ui.available_width() - 90.0, 25.0],
            TextEdit::singleline(&mut self.chat_input)
                .font(FontId::proportional(18.0))
                .vertical_align(Align::Center)
                .hint_text("Type a message and press Enter..."),
        )
    }

    fn render_chat_send_button(&mut self, ui: &mut Ui) -> bool {
        ui.add_sized(
            [80.0, 30.0],
            Button::new(RichText::new("Send").color(APP_BACKGROUND).strong())
                .fill(ACCENT_HIGHLIGHT),
        )
        .clicked()
    }

    fn send_chat_message(&mut self) {
        if self.chat_input.trim().is_empty() {
            return;
        }

        if self.chat_tab == ChatTab::Group
            && !self
                .group_name
                .as_deref()
                .is_some_and(|group_name| !group_name.is_empty())
        {
            self.log.push(
                "ERR: Join or create a group before sending group chat messages.".to_string(),
            );
            return;
        }

        let msg = self.chat_input.trim().to_string();

        let scope = match self.chat_tab {
            ChatTab::Global => "GLOBAL",
            ChatTab::Room => "ROOM",
            ChatTab::Group => "GROUP",
        };

        let line = format!("{}: {}", self.player_name, msg);

        match self.chat_tab {
            ChatTab::Global => {
                self.chat_global.push(line);
                App::trim_message_history(&mut self.chat_global, 200);
            }
            ChatTab::Room => {
                let history = self
                    .room_chat_history
                    .entry(self.room_id.clone())
                    .or_default();
                history.push(line);
                App::trim_message_history(history, 200);
            }
            ChatTab::Group => {
                self.chat_group.push(line);
                App::trim_message_history(&mut self.chat_group, 200);
            }
        }

        self.queue_command(&format!("CHAT {scope} {msg}"));
        self.chat_input.clear();
    }

    pub fn render_chat_input_bar(&mut self, ui: &mut Ui, height: Option<f32>) {
        let width = ui.available_width();
        let p_size = vec2(width - 10.0, height.unwrap_or(50.0));
        let opt = PanelOptions {
            width: Some(p_size.x),
            height: Some(p_size.y),
            outer_margin_x: Some(0),
            outer_margin_y: Some(0),
            ..Default::default()
        };

        ui.horizontal(|ui| {
            ui.add_space(5.0);
            create_panel_frame(ui, opt, |ui| {
                ui.horizontal_centered(|ui| {
                    let response = self.render_chat_input(ui);

                    let enter_pressed =
                        response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.render_chat_send_button(ui) || enter_pressed {
                            self.send_chat_message();
                            response.request_focus();
                        }
                    });
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_chat_is_not_sent_without_group_membership() {
        let mut app = App {
            chat_tab: ChatTab::Group,
            chat_input: "hello group".to_string(),
            ..App::default()
        };

        app.send_chat_message();

        assert!(app.chat_group.is_empty());
        assert_eq!(app.chat_input, "hello group");
        assert_eq!(
            app.log,
            ["ERR: Join or create a group before sending group chat messages."]
        );
    }
}
