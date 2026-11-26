use crate::gui::state::{App, QuestInfo};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct RoomJson {
    id: String,
    name: String,
    description: String,
    exits: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct LookResponse {
    items: Vec<String>,
    npcs: Vec<String>,
    #[serde(default)]
    hostile_npcs: Vec<String>,
    players: Vec<String>,
    room: RoomJson,
}

impl App {
    pub fn clean(&mut self, items: impl IntoIterator<Item = String>) -> Vec<String> {
        items
            .into_iter()
            .map(|s| {
                let name = s.split('.').nth(1).unwrap_or(&s);
                format!("{}{}", name[..1].to_uppercase(), &name[1..])
            })
            .collect()
    }

    pub fn trim_message_history(list: &mut Vec<String>, n: usize) {
        if list.len() > n {
            let excess = list.len() - n;
            list.drain(0..excess);
        }
    }

    pub fn parse_look_output(&mut self, data: String) -> Result<(), Box<dyn std::error::Error>> {
        let response: LookResponse = serde_json::from_str(&data)?;

        self.room_id = response.room.id;
        self.room_chat_history
            .entry(self.room_id.clone())
            .or_default();
        self.room_name = response.room.name;
        self.room_description = response.room.description;

        self.room_available_quests.clear();

        self.room_exits = response
            .room
            .exits
            .into_iter()
            .map(|(direction, destination)| {
                let room = destination.split('.').nth(1).unwrap_or(&destination);
                format!(
                    "{} ({})",
                    crate::gui::utils::format_name(room),
                    crate::gui::utils::format_name(&direction)
                )
            })
            .collect();

        let raw_npcs = response.npcs.clone();
        self.room_hostile_npcs = self.clean(response.hostile_npcs);
        self.room_npcs = self.clean(response.npcs);
        self.room_items = self.clean(response.items);
        self.room_players = response.players;

        for raw_npc in raw_npcs {
            self.query_npc_quest(raw_npc.to_string());
        }

        Ok(())
    }

    pub fn parse_available_quests(
        &mut self,
        raw_npc_id: &str,
        payload: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let parsed_quests: HashMap<String, QuestInfo> = serde_json::from_str(payload)?;

        for (quest_id, mut quest) in parsed_quests {
            if !self.quests.contains_key(&quest_id)
                && !self.room_available_quests.iter().any(|q| q.id == quest_id)
            {
                quest.id = quest_id;
                quest.npc_id = raw_npc_id.to_string();
                self.room_available_quests.push(quest);
            }
        }

        Ok(())
    }

    pub fn parse_accepted_quest(
        &mut self,
        payload: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let parsed_quests: HashMap<String, QuestInfo> = serde_json::from_str(payload)?;
        for (id, mut quest) in parsed_quests {
            self.room_available_quests.retain(|q| q.id != id);
            quest.id = id.clone();
            self.quests.insert(id, quest);
        }
        Ok(())
    }

    pub fn parse_active_quests(&mut self, payload: &str) -> Result<(), Box<dyn std::error::Error>> {
        let entries: Vec<serde_json::Value> = serde_json::from_str(payload)?;

        for entry in entries {
            let quest_id = entry["quest_id"].as_str().unwrap_or_default().to_string();
            let status = entry["status"].as_str().unwrap_or_default();

            let mut quest: QuestInfo = serde_json::from_value(entry["def"].clone())?;
            quest.id = quest_id.clone();
            quest.is_completed = status == "completed";

            self.quests.insert(quest_id, quest);
        }

        Ok(())
    }

    pub fn parse_quest_output(&mut self, data: &str) -> Result<(), Box<dyn std::error::Error>> {
        let parsed_quests: HashMap<String, QuestInfo> = serde_json::from_str(data)?;
        for (id, mut quest) in parsed_quests {
            quest.id = id.clone();
            self.quests.insert(id, quest);
        }
        Ok(())
    }

    pub fn pickup_item(&mut self, name: &str) {
        let item = name.trim().to_lowercase();
        let pos = self
            .room_items
            .iter()
            .position(|i| i.to_lowercase() == item);

        if let Some(pos) = pos {
            let item = self.room_items.remove(pos);
            self.inventory.push(item);
        } else {
            self.status_text.0 = format!("There is no \"{name}\" here to take.");
        }

        self.queue_command(&format!("TAKE {name}"));
    }

    pub fn drop_item(&mut self, name: &str) {
        let needle = name.trim().to_lowercase();
        let pos = self
            .inventory
            .iter()
            .position(|i| i.to_lowercase() == needle);

        if let Some(pos) = pos {
            let item = self.inventory.remove(pos);
            self.room_items.push(item);
        } else {
            self.status_text.0 = format!("You don't have \"{name}\" to drop.");
        }

        self.queue_command(&format!("DROP {name}"));
    }

    pub fn use_item(&mut self, name: &str) {
        self.queue_command(&format!("HEAL {name}"));
    }

    pub fn change_room(&mut self, direction: &str) {
        let dir = direction.split(" -> ").next().unwrap_or(direction).trim();
        self.queue_command(&format!("MOVE {}", dir.to_lowercase()));
    }

    pub fn talk_npc(&mut self, npc_name: &str) {
        self.queue_command(&format!("TALK {npc_name}"));
    }

    pub fn query_npc_quest(&mut self, raw_npc_name: String) {
        self.pending_npc_queries.push_back(raw_npc_name.to_string());
        //self.queue_command(&format!("QUEST {raw_npc_name}"));
    }

    pub fn attack_target(&mut self, target: &str) {
        self.queue_command(&format!("ATTACK {target}"));
    }

    pub fn refresh_inventory(&mut self) {
        self.queue_command("INVENTORY");
    }

    pub fn refresh_room(&mut self) {
        self.queue_command("LOOK");
    }
}
