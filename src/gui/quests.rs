use crate::gui::state::{App, ObjectiveKind, QuestInfo};
use crate::gui::theme::*;
use crate::gui::utils::format_name;
use eframe::egui::*;
use std::collections::HashMap;

impl App {
    fn render_quest_card<H, C>(&mut self, ui: &mut Ui, q: QuestInfo, header_action: H, content: C)
    where
        H: FnOnce(&mut Ui, &mut Self),
        C: FnOnce(&mut Ui, &mut Self),
    {
        let opt = PanelOptions {
            width: Some(ui.available_width() - 19.0),
            inner_margin_x: Some(8),
            inner_margin_y: Some(6),
            outer_margin_x: Some(0),
            outer_margin_y: Some(2),
            ..Default::default()
        };

        create_panel_frame(ui, opt, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&q.name)
                            .color(ACCENT_HIGHLIGHT)
                            .strong()
                            .size(14.0),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        header_action(ui, self);
                    });
                });

                if !q.description.is_empty() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(&q.description).color(TEXT_PRIMARY).size(13.0));
                }

                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    self.render_quest_objectives(ui, &q.objectives);

                    ui.add_space(2.0);
                    ui.separator();
                    ui.add_space(2.0);

                    self.render_quest_rewards(ui, &q.reward);
                });

                content(ui, self);
            });
        });
    }

    fn render_quest_objectives(&mut self, ui: &mut Ui, objectives: &HashMap<String, u32>) {
        ui.label(
            RichText::new("Objective: ")
                .color(ACCENT_HIGHLIGHT)
                .strong()
                .size(13.0),
        );

        if objectives.is_empty() {
            ui.label(
                RichText::new("(none)")
                    .color(TEXT_SECONDARY_MUTED)
                    .size(13.0),
            );
            return;
        }

        let text = objectives
            .iter()
            .map(|(target, count)| {
                let kind = ObjectiveKind::from_target(target);
                let name = format_name(target.split('.').next_back().unwrap_or(target));
                format!("{} {count} {name}", kind.verb())
            })
            .collect::<Vec<_>>()
            .join(", ");

        ui.label(RichText::new(text).color(TEXT_PRIMARY).size(13.0));
    }

    fn render_quest_rewards(&mut self, ui: &mut Ui, rewards: &HashMap<String, u32>) {
        ui.label(
            RichText::new("Reward: ")
                .color(ACCENT_HIGHLIGHT)
                .strong()
                .size(13.0),
        );

        if rewards.is_empty() {
            ui.label(
                RichText::new("(none)")
                    .color(TEXT_SECONDARY_MUTED)
                    .size(13.0),
            );
            return;
        }

        let text = rewards
            .iter()
            .map(|(target, count)| {
                let name = format_name(target.split('.').next_back().unwrap_or(target));
                format!("{count} {name}")
            })
            .collect::<Vec<_>>()
            .join(", ");

        ui.label(RichText::new(text).color(TEXT_PRIMARY).size(13.0));
    }

    fn render_quest_header(&mut self, ui: &mut Ui, label: &str, color: Color32) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).color(color).strong().size(13.0));
        });
        ui.add_space(4.0);
    }

    fn render_empty_state(&mut self, ui: &mut Ui, id: &str, text: &str) {
        ui.indent(id, |ui| {
            ui.label(RichText::new(text).color(TEXT_SECONDARY_MUTED));
        });
    }

    pub fn filter_quests(&mut self, completed: bool) -> Vec<(String, QuestInfo)> {
        self.quests
            .iter()
            .filter(|(_, q)| q.is_completed == completed)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    pub fn render_quests(&mut self, ui: &mut Ui) {
        render_section_title(ui, "Quests");
        ui.add_space(8.0);

        self.render_pending_quests(ui);
        self.render_active_quests(ui);
    }

    fn render_pending_quests(&mut self, ui: &mut Ui) {
        let quests = self.room_available_quests.clone();

        if quests.is_empty() {
            return;
        }

        self.render_quest_header(ui, "📜 Pending Quests", TEXT_PRIMARY);

        for quest in quests {
            self.render_quest_card(
                ui,
                quest.clone(),
                |ui, app| {
                    if ui.button(RichText::new("X").color(STATUS_DANGER)).clicked() {
                        app.room_available_quests
                            .retain(|pending| pending.id != quest.id);
                    }
                },
                |ui, app| {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("Accept")).clicked() {
                            let npc_short = quest.npc_id.split('.').nth(1).unwrap_or(&quest.npc_id);
                            app.queue_command(&format!(
                                "ACTIVATE_QUEST {} {}",
                                quest.id, npc_short
                            ));
                            if let Some(pos) = app
                                .room_available_quests
                                .iter()
                                .position(|q| q.id == quest.id)
                            {
                                let quest = app.room_available_quests.remove(pos);
                                app.quests.insert(quest.id.clone(), quest);
                            }
                        }
                    });
                },
            );
        }
    }

    fn render_active_quests(&mut self, ui: &mut Ui) {
        let quests = self.filter_quests(false);

        self.render_quest_header(ui, "🛡️ Active Quests", TEXT_PRIMARY);
        if quests.is_empty() {
            self.render_empty_state(ui, "active_empty_indent", "(No active quests)");
            return;
        }

        for (id, quest) in quests {
            self.render_quest_card(
                ui,
                quest.clone(),
                |ui, app| {
                    if ui.button(RichText::new("X").color(STATUS_DANGER)).clicked() {
                        app.quests.remove(&id);
                        app.queue_command(&format!("FORGET_QUEST {}", quest.id));
                    }
                },
                |ui, app| {
                    if ui
                        .button(RichText::new("Turn In").color(TEXT_PRIMARY))
                        .clicked()
                    {
                        app.queue_command(&format!("COMPLETE_QUEST {id}"));
                    }
                },
            );
        }
    }
}
