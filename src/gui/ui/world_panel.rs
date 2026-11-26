use crate::gui::state::{App, GroupData};
use crate::gui::theme::*;
use crate::gui::utils::format_name;
use eframe::egui::{Align, Button, Color32, ComboBox, Layout, RichText, ScrollArea, Ui};

impl App {
    pub fn render_world_panel(&mut self, ui: &mut Ui, width: f32, height: f32) {
        let opt = PanelOptions {
            width: Some(width),
            height: Some(height),
            outer_margin_x: Some(0),
            outer_margin_y: Some(0),
            ..Default::default()
        };

        create_panel_frame(ui, opt, |ui| {
            self.render_room_header(ui);
            ui.separator();

            ScrollArea::vertical()
                .id_salt("world_scroll")
                .show(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                        ui.vertical(|ui| {
                            self.render_quests(ui);
                            ui.separator();

                            self.render_npcs(ui);
                            ui.separator();

                            self.render_room_items(ui);
                            ui.separator();

                            self.render_inventory(ui);
                            ui.separator();

                            self.render_exits(ui);
                            ui.separator();

                            ui.horizontal(|ui| {
                                let panel_gap = ui.spacing().item_spacing.x * 4.0 + 6.0;
                                let panel_width = (ui.available_width() - panel_gap).max(0.0) / 2.0;
                                let opt = PanelOptions {
                                    width: Some(panel_width),
                                    min_height: Some(60.0),
                                    transparent: Some(true),
                                    inner_margin_x: Some(0),
                                    inner_margin_y: Some(0),
                                    outer_margin_x: Some(0),
                                    outer_margin_y: Some(0),
                                    ..Default::default()
                                };

                                // Left
                                create_panel_frame(ui, opt, |ui| {
                                    ScrollArea::vertical()
                                        .id_salt("players_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            self.render_players_here(ui);
                                        });
                                });

                                ui.add_space(2.5);
                                ui.separator();
                                ui.add_space(2.5);

                                self.render_group_section(ui);
                            });
                        });
                    });
                });
        });
    }

    fn render_quick_actions_menu(&mut self, ui: &mut Ui) {
        let mut command = None;

        ComboBox::from_id_salt("quick_actions_menu")
            .selected_text("⚡ Quick Actions")
            .show_ui(ui, |ui| {
                for (label, action) in [
                    ("👁 LOOK", "LOOK"),
                    ("👤 WHO", "WHO"),
                    ("❤ STATUS", "STATUS"),
                    ("📜 QUESTS", "QUESTS"),
                    ("📦 INVENTORY", "INVENTORY"),
                    ("👻 SOULS", "SOULS"),
                    ("👥 PLAYERS", "PLAYERS"),
                ] {
                    if ui.button(label).clicked() {
                        command = Some(action);
                    }
                }
            });

        if let Some(command) = command {
            self.queue_command(command);
        }
    }

    fn render_room_header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            render_section_title(ui, self.room_name.as_str());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.render_quick_actions_menu(ui);
            });
        });

        ui.label(
            RichText::new(&self.room_description)
                .color(Color32::WHITE)
                .italics()
                .size(15.0),
        );
    }

    fn render_exits(&mut self, ui: &mut Ui) {
        render_section_title(ui, "Exits");

        if self.room_exits.is_empty() {
            ui.label(RichText::new("(none)").color(TEXT_SECONDARY_MUTED));
        } else {
            ui.with_layout(
                Layout::left_to_right(Align::TOP).with_main_wrap(true),
                |ui| {
                    for (i, exit) in self.room_exits.clone().iter().enumerate() {
                        if i > 0 {
                            ui.add_space(5.0);
                        }

                        let btn = ui
                            .add(Button::new(RichText::new(format_name(exit))))
                            .clicked();

                        if btn {
                            let e = exit
                                .split(" ")
                                .nth(1)
                                .unwrap()
                                .trim_start_matches('(')
                                .trim_end_matches(')');
                            self.queue_command(&format!("MOVE {e}"));
                            self.queue_command("LOOK");
                        }
                    }
                },
            );
        }
    }

    fn render_players_here(&mut self, ui: &mut Ui) {
        let players = self.world_players.clone();

        ui.vertical(|ui| {
            render_section_title(ui, "Players");

            if players.is_empty() {
                ui.label(RichText::new("(none)").color(TEXT_SECONDARY_MUTED));
            }

            ui.with_layout(
                Layout::left_to_right(Align::TOP).with_main_wrap(true),
                |ui| {
                    for (i, p) in players.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(5.0);
                        }

                        let selected_player = p.clone();
                        let has_group = self.group_name.as_deref().is_some_and(|s| !s.is_empty());
                        let is_group_leader = self
                            .group_name
                            .as_ref()
                            .and_then(|group_name| self.groups.get(group_name))
                            .is_some_and(|group| group.leader == self.player_name);
                        let mut group_action = None;

                        if p == &self.player_name {
                            ui.add(Button::new(RichText::new(p)));
                        } else {
                            button_with_popup(
                                ui,
                                p,
                                p,
                                &mut self.exit_menu_open,
                                &mut self.exit_menu_pos,
                                &mut self.exit_menu_id,
                                |ui| {
                                    if !has_group {
                                        if ui.button("Join").clicked() {
                                            group_action =
                                                Some(format!("GROUP JOIN {selected_player}"));
                                        }
                                    } else if is_group_leader && ui.button("Invite").clicked() {
                                        group_action = Some(format!("GROUP INVITE {p}"));
                                    }
                                },
                            );
                        }

                        if let Some(command) = group_action {
                            self.queue_command(&command);
                            self.exit_menu_open = false;
                        }
                    }
                },
            );
        });
    }

    fn render_group_section(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            render_section_title(ui, "GROUP");

            ui.with_layout(
                Layout::left_to_right(Align::TOP).with_main_wrap(true),
                |ui| {
                    let has_group = self.group_name.as_deref().is_some_and(|s| !s.is_empty());

                    if !has_group {
                        // Create Group Button
                        if ui.add(Button::new(RichText::new("Create"))).clicked() {
                            self.group_name = Some(self.player_name.clone());
                            self.groups.insert(
                                self.player_name.clone(),
                                GroupData {
                                    leader: self.player_name.clone(),
                                    players: vec![self.player_name.clone()],
                                },
                            );

                            self.queue_command("GROUP CREATE");
                        }
                    } else {
                        let group_name = self.group_name.clone().unwrap_or_default();

                        if ui.add(Button::new(RichText::new("Leave"))).clicked() {
                            self.queue_command("GROUP LEAVE");

                            if let Some(group) = self.groups.get_mut(&group_name) {
                                group.players.retain(|p| p != &self.player_name);

                                if group.leader == self.player_name || group.players.is_empty() {
                                    self.groups.remove(&group_name);
                                }
                            }

                            self.group_name = None;
                        }

                        ui.add_space(2.5);
                        ui.separator();
                        ui.add_space(2.5);

                        if let Some(group) = self.groups.get(&group_name) {
                            let leader = group.leader.clone();
                            let is_leader = leader == self.player_name;
                            let mut members = group.players.clone();
                            members.sort_by_key(|player| if player == &leader { 0 } else { 1 });
                            ui.with_layout(
                                Layout::left_to_right(Align::TOP).with_main_wrap(true),
                                |ui| {
                                    for p in &members {
                                        let color = if p == &leader {
                                            ACCENT_HIGHLIGHT
                                        } else {
                                            TEXT_PRIMARY
                                        };
                                        if is_leader && p != &self.player_name {
                                            let member_id = format!("group_member_{p}");
                                            let member_name = p.clone();
                                            let mut kick = false;

                                            button_with_popup(
                                                ui,
                                                &member_id,
                                                p,
                                                &mut self.exit_menu_open,
                                                &mut self.exit_menu_pos,
                                                &mut self.exit_menu_id,
                                                |ui| {
                                                    if ui.button("Kick").clicked() {
                                                        kick = true;
                                                    }
                                                },
                                            );

                                            if kick {
                                                self.queue_command(&format!(
                                                    "GROUP KICK {member_name}"
                                                ));
                                                self.exit_menu_open = false;
                                            }
                                        } else {
                                            ui.add(Button::new(RichText::new(p).color(color)));
                                        }
                                    }
                                },
                            );
                        }
                    }
                },
            );
        });
    }

    fn render_npcs(&mut self, ui: &mut Ui) {
        let exit_height = 30.0;
        let npcs = self.room_npcs.clone();

        ui.horizontal(|ui| {
            render_section_title(ui, "Npcs");
            if !self.room_hostile_npcs.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut flee_direction = None;
                    ui.menu_button("Flee", |ui| {
                        for exit in self.room_exits.clone() {
                            let Some((_, direction)) = exit.split_once('(') else {
                                continue;
                            };
                            let direction = direction.trim_end_matches(')').trim();
                            if ui.button(&exit).clicked() {
                                flee_direction = Some(direction.to_string());
                            }
                        }
                    });
                    if let Some(direction) = flee_direction {
                        self.queue_command(&format!("FLEE {direction}"));
                        self.queue_command("LOOK");
                    }
                    if ui.button("Defend").clicked() {
                        self.queue_command("DEFEND");
                    }
                });
            }
        });

        if npcs.is_empty() {
            ui.label(RichText::new("(none)").color(TEXT_SECONDARY_MUTED));
            return;
        }

        ui.with_layout(
            Layout::left_to_right(Align::TOP).with_main_wrap(true),
            |ui| {
                for (i, npc) in npcs.clone().iter().enumerate() {
                    if i > 0 {
                        ui.add_space(5.0);
                    }
                    render_clickable_frame(ui, None, Some(exit_height), |ui| {
                        let opt = PanelOptions {
                            width: None,
                            height: Some(exit_height),
                            inner_margin_x: Some(10),
                            inner_margin_y: Some(5),
                            outer_margin_x: Some(0),
                            outer_margin_y: Some(0),
                            ..Default::default()
                        };
                        create_panel_frame(ui, opt, |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(RichText::new(npc).color(TEXT_PRIMARY));
                                ui.add_space(2.5);
                                ui.separator();
                                ui.add_space(2.5);

                                let talk_btn = ui.add(Button::new("Talk"));
                                if talk_btn.clicked() {
                                    self.status_text.0 =
                                        format!("{npc} says: \"Welcome, traveler.\"");
                                    self.talk_npc(npc);
                                }

                                ui.add_space(5.0);
                                let quest_btn = ui.add(Button::new("Quest"));
                                if quest_btn.clicked() {
                                    self.queue_command(&format!("QUEST {npc}"));
                                }

                                ui.add_space(5.0);
                                let attack_btn = ui
                                    .add(Button::new(RichText::new("Attack").color(STATUS_DANGER)));
                                if attack_btn.clicked() {
                                    self.attack_target(npc);
                                }
                            });
                        });
                    });
                }
            },
        );
    }

    fn render_room_items(&mut self, ui: &mut Ui) {
        let exit_height = 30.0;
        render_section_title(ui, "Items in Room");

        let room_items = self.room_items.clone();
        if room_items.is_empty() {
            ui.label(RichText::new("(Empty)").color(TEXT_SECONDARY_MUTED));
        }

        ui.with_layout(
            Layout::left_to_right(Align::TOP).with_main_wrap(true),
            |ui| {
                for (i, item) in room_items.clone().iter().enumerate() {
                    if i > 0 {
                        ui.add_space(5.0);
                    }

                    render_clickable_frame(ui, None, Some(exit_height), |ui| {
                        let opt = PanelOptions {
                            width: None,
                            height: Some(exit_height),
                            inner_margin_x: Some(10),
                            inner_margin_y: Some(5),
                            outer_margin_x: Some(0),
                            outer_margin_y: Some(0),
                            ..Default::default()
                        };

                        create_panel_frame(ui, opt, |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(RichText::new(format_name(item)).color(TEXT_PRIMARY));

                                ui.add_space(2.5);
                                ui.separator();
                                ui.add_space(2.5);

                                if ui.add(Button::new("Take")).clicked() {
                                    self.pickup_item(item);
                                }
                            });
                        });
                    });
                }
            },
        );
    }

    fn render_inventory(&mut self, ui: &mut Ui) {
        let inv = self.inventory.clone();
        let exit_height = 30.0;
        let mut stacked_items: Vec<(String, usize)> = Vec::new();

        for item in inv {
            if let Some((_, amount)) = stacked_items.iter_mut().find(|(name, _)| name == &item) {
                *amount += 1;
            } else {
                stacked_items.push((item, 1));
            }
        }

        ui.label(
            RichText::new("Inventory")
                .color(ACCENT_HIGHLIGHT)
                .size(15.0),
        );
        ui.add_space(5.0);

        if stacked_items.is_empty() {
            ui.label(RichText::new("(Empty)").color(TEXT_SECONDARY_MUTED));
        }

        ui.with_layout(
            Layout::left_to_right(Align::TOP).with_main_wrap(true),
            |ui| {
                for (i, (item, amount)) in stacked_items.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(5.0);
                    }

                    render_clickable_frame(ui, None, Some(exit_height), |ui| {
                        let opt = PanelOptions {
                            width: None,
                            height: Some(exit_height),
                            inner_margin_x: Some(10),
                            inner_margin_y: Some(5),
                            outer_margin_x: Some(0),
                            outer_margin_y: Some(0),
                            ..Default::default()
                        };
                        create_panel_frame(ui, opt, |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(RichText::new(format_name(item)).color(TEXT_PRIMARY));
                                ui.label(
                                    RichText::new(format!("×{amount}"))
                                        .color(ACCENT_HIGHLIGHT)
                                        .strong()
                                        .size(15.0),
                                );

                                ui.add_space(2.5);
                                ui.separator();
                                ui.add_space(2.5);

                                if ui.add(Button::new("Use")).clicked() {
                                    self.use_item(item);
                                }

                                ui.add_space(5.0);
                                if ui.add(Button::new("Drop")).clicked() {
                                    self.drop_item(item);
                                }
                            });
                        });
                    });
                }
            },
        );
    }
}
