use crate::gui::state::{App, ChatTab, GroupData, ObjectiveKind};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc::channel;
use tokio::sync::oneshot;
use tokio::time::{Duration, timeout};

impl App {
    pub fn update_from_network(&mut self) {
        while let Ok(msg) = self._rx.try_recv() {
            self.handle_network_message(msg);
        }
    }

    fn handle_network_message(&mut self, msg: String) {
        match msg.as_str() {
            "SYS: AUTH_SUCCESS" => {
                self.connected = true;
                self.connect_status = format!("Connected as {}", self.player_name);
                self.log.push(format!(
                    "SYS: Authenticated successfully as {}",
                    self.player_name
                ));

                self.queue_command("LOOK");
                self.queue_command("QUESTS");
                self.queue_command("PLAYERS");
            }
            line if line.starts_with("SYS: AUTH_FAILED") => {
                self.connected = false;
                let reason = line
                    .strip_prefix("SYS: AUTH_FAILED ")
                    .unwrap_or("Authentication failed");
                self.connect_status = format!("Authentication failed: {reason}");
                self.log
                    .push(format!("SYS: Authentication failed: {reason}"));
            }
            line if line.starts_with("SYS: CONNECTION_FAILED ") => {
                self.connected = false;
                let reason = line
                    .strip_prefix("SYS: CONNECTION_FAILED ")
                    .unwrap_or("Connection failed");
                self.connect_status = format!("Connection failed: {reason}");
                self.log.push(format!("SYS: Connection failed: {reason}"));
            }
            line if line.starts_with("S: EVT GLOBAL CHAT ") => {
                self.handle_chat_event(line, "S: EVT GLOBAL CHAT ", ChatTab::Global);
            }
            line if line.starts_with("S: EVT ROOM CHAT ") => {
                self.handle_chat_event(line, "S: EVT ROOM CHAT ", ChatTab::Room);
            }
            line if line.starts_with("S: EVT GROUP CHAT ") => {
                self.handle_chat_event(line, "S: EVT GROUP CHAT ", ChatTab::Group);
            }
            line if line.starts_with("S: EVT STATS players=") => {
                if let Ok(count) = line
                    .trim_start_matches("S: EVT STATS players=")
                    .parse::<usize>()
                {
                    self.server_players = count;
                }
                self.log.push(line.to_string());
            }
            "S: EVT GROUP KICKED" => {
                self.group_name = None;
                self.groups.clear();
                self.log.push("S: EVT GROUP KICKED".to_string());
            }
            line if line.starts_with("S: EVT ROOM TAKE ")
                || line.starts_with("S: EVT ROOM DROP ") =>
            {
                self.queue_command("LOOK");
                self.log.push(line.to_string());
            }
            line if line.starts_with("S: EVT GROUP MEMBERS ") => {
                let data = line.trim_start_matches("S: EVT GROUP MEMBERS ");
                let Some((leader_part, members_part)) = data.split_once(" members=") else {
                    self.log
                        .push(format!("ERR: Invalid group members event: {line}"));
                    return;
                };
                let Some(leader) = leader_part.strip_prefix("leader=") else {
                    self.log
                        .push(format!("ERR: Invalid group leader event: {line}"));
                    return;
                };

                self.group_name = Some(leader.to_string());
                self.groups.insert(
                    leader.to_string(),
                    GroupData {
                        leader: leader.to_string(),
                        players: members_part
                            .split(',')
                            .filter(|member| !member.is_empty())
                            .map(str::to_string)
                            .collect(),
                    },
                );
                self.log.push(line.to_string());
            }
            line if line.starts_with("S: EVT GROUP JOIN ") => {
                let joined = line
                    .trim_start_matches("S: EVT GROUP JOIN ")
                    .trim()
                    .to_string();

                if let Some(leader_name) = self.group_name.clone() {
                    let group =
                        self.groups
                            .entry(leader_name.clone())
                            .or_insert_with(|| GroupData {
                                leader: leader_name.clone(),
                                players: Vec::new(),
                            });

                    if !group.players.contains(&joined) {
                        group.players.push(joined);
                    }
                }

                self.log.push(line.to_string());
            }
            line if line.starts_with("S: EVT GROUP LEAVE ") => {
                self.handle_group_leave(line);
            }
            _ => self.handle_server_response(&msg),
        }
    }

    fn handle_chat_event(&mut self, line: &str, prefix: &str, scope: ChatTab) {
        let Some((username, message)) = line
            .strip_prefix(prefix)
            .and_then(|payload| payload.split_once(' '))
        else {
            self.log.push(line.to_string());
            return;
        };

        let chat = match scope {
            ChatTab::Global => &mut self.chat_global,
            ChatTab::Room => self
                .room_chat_history
                .entry(self.room_id.clone())
                .or_default(),
            ChatTab::Group => &mut self.chat_group,
        };
        chat.push(format!("{username}: {message}"));
        App::trim_message_history(chat, 200);
        self.log.push(line.to_string());
    }

    fn handle_group_leave(&mut self, line: &str) {
        let left = line
            .trim_start_matches("S: EVT GROUP LEAVE ")
            .trim()
            .to_string();

        if let Some(leader_name) = self.group_name.clone() {
            if let Some(group) = self.groups.get_mut(&leader_name) {
                group.players.retain(|player| player != &left);
            }

            if left == self.player_name || left == leader_name {
                self.groups.remove(&leader_name);
                self.group_name = None;
            }
        }

        self.log.push(line.to_string());
    }

    fn handle_server_response(&mut self, msg: &str) {
        let payload = msg.strip_prefix("S: OK ").unwrap_or(msg);

        self.handle_quest_completion(msg, payload);
        self.handle_combat_response(payload);
        self.handle_response_payload(msg, payload);
        self.sync_group_from_response(payload);
        self.log.push(msg.to_string());
    }

    fn handle_quest_completion(&mut self, msg: &str, payload: &str) {
        if !["OK", "complete_quest"]
            .iter()
            .all(|part| msg.contains(part))
        {
            return;
        }

        let q_id = payload
            .split("complete_quest=")
            .nth(1)
            .unwrap_or("")
            .trim()
            .to_string();
        let Some(quest) = self.quests.remove(&q_id) else {
            return;
        };

        let mut needs_look = false;
        let mut needs_inventory = false;

        for (target, count) in &quest.objectives {
            match ObjectiveKind::from_target(target) {
                ObjectiveKind::Collect => {
                    if let Some(name) = target.strip_prefix("item.") {
                        for _ in 0..*count {
                            if let Some(pos) = self.inventory.iter().position(|item| item == name) {
                                self.inventory.remove(pos);
                            }
                        }
                    }
                    needs_inventory = true;
                }
                ObjectiveKind::Defeat | ObjectiveKind::Unknown => needs_look = true,
            }
        }

        needs_inventory |= !quest.reward.is_empty();

        if needs_look {
            self.queue_command("LOOK");
        }
        if needs_inventory {
            self.queue_command("INVENTORY");
        }
    }

    fn handle_combat_response(&mut self, payload: &str) {
        let Ok(combat) = serde_json::from_str::<serde_json::Value>(payload) else {
            return;
        };

        let status = combat.get("status").and_then(|value| value.as_str());
        let target_hp = combat.get("target_hp").and_then(|value| value.as_i64());
        let used_item = combat.get("hp").is_some() && combat.get("max_hp").is_some();

        if status == Some("defeated") {
            self.status_text.0 = "You died and respawned.".to_string();
            self.queue_command("LOOK");
        }

        if used_item {
            self.queue_command("INVENTORY");
        }

        if status == Some("victory") && target_hp == Some(0) {
            self.status_text.0 = "Enemy defeated!".to_string();
            self.queue_command("LOOK");
        }
    }

    fn handle_response_payload(&mut self, msg: &str, payload: &str) {
        if let Some(players) = payload.trim().strip_prefix("PLAYERS ") {
            match serde_json::from_str::<Vec<String>>(players) {
                Ok(players) => self.world_players = players,
                Err(error) => self
                    .log
                    .push(format!("ERR: Failed to parse players list: {error}")),
            }
        } else if ["items", "npcs", "players"]
            .iter()
            .all(|part| msg.contains(part))
        {
            self.pending_npc_queries.clear();
            if let Err(error) = self.parse_look_output(payload.to_string()) {
                self.log
                    .push(format!("ERR: Failed to process the room: {error}"));
            }
        } else if payload.trim_start().starts_with('[') && payload.contains("quest_id") {
            if let Err(error) = self.parse_active_quests(payload) {
                self.log
                    .push(format!("ERR: Failed to parse active quests: {error}"));
            }
        } else if payload.contains("objectives") && payload.contains("reward") {
            let raw_npc = self.pending_npc_queries.pop_front().unwrap_or_default();

            if let Err(error) = self.parse_available_quests(&raw_npc, payload) {
                self.log
                    .push(format!("ERR: Failed to parse available quest: {error}"));
            }
        } else if payload.trim_start().starts_with('[') && payload.contains("quest_id") {
            if let Err(error) = self.parse_active_quests(payload) {
                self.log
                    .push(format!("ERR: Failed to parse active quests: {error}"));
            }
        } else if let Ok(items) = serde_json::from_str::<Vec<String>>(payload.trim()) {
            self.inventory = items
                .iter()
                .map(|item| item.strip_prefix("item.").unwrap_or(item).to_string())
                .collect();
        }
    }

    fn sync_group_from_response(&mut self, payload: &str) {
        let Some(leader_name) = payload
            .split_once("group=")
            .map(|(_, name)| name.trim_end_matches(')').trim())
        else {
            return;
        };

        if self
            .group_name
            .as_deref()
            .is_some_and(|name| !name.is_empty())
        {
            return;
        }

        let leader_name = leader_name.to_string();
        self.group_name = Some(leader_name.clone());

        let group = self
            .groups
            .entry(leader_name.clone())
            .or_insert_with(|| GroupData {
                leader: leader_name.clone(),
                players: vec![leader_name.clone()],
            });
        if !group.players.contains(&self.player_name) {
            group.players.push(self.player_name.clone());
        }
    }

    pub fn connect_to_server(&mut self) {
        self.log.clear();

        let addr = self.server_addr.clone();
        let username = self.player_name.clone();

        let (cmd_tx, mut cmd_rx) = channel::<String>(32);
        self.cmd_tx = Some(cmd_tx);

        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        self.shutdown_tx = Some(stop_tx);

        let log_tx = self.tx.clone();

        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");

            runtime.block_on(async move {
                let stream = match timeout(Duration::from_secs(5), TcpStream::connect(&addr)).await
                {
                    Ok(Ok(stream)) => stream,
                    Ok(Err(error)) => {
                        let _ = log_tx
                            .send(format!("SYS: CONNECTION_FAILED {addr}: {error}"))
                            .await;
                        return;
                    }
                    Err(_) => {
                        let _ = log_tx
                            .send(format!("SYS: CONNECTION_FAILED timed out connecting to {addr}"))
                            .await;
                        return;
                    }
                };

                let (reader, mut writer) = stream.into_split();
                let mut lines = BufReader::new(reader).lines();

                let hello_msg = match timeout(Duration::from_secs(5), lines.next_line()).await {
                    Ok(Ok(Some(message))) => message,
                    Ok(Ok(None)) => {
                        let _ = log_tx
                            .send(
                                "SYS: CONNECTION_FAILED server closed before sending its greeting"
                                    .to_string(),
                            )
                            .await;
                        return;
                    }
                    Ok(Err(error)) => {
                        let _ = log_tx
                            .send(format!("SYS: CONNECTION_FAILED reading server greeting: {error}"))
                            .await;
                        return;
                    }
                    Err(_) => {
                        let _ = log_tx
                            .send(
                                "SYS: CONNECTION_FAILED timed out waiting for server greeting"
                                    .to_string(),
                            )
                            .await;
                        return;
                    }
                };
                let _ = log_tx.send(format!("S: {hello_msg}")).await;

                let connect_cmd = format!("CONNECT {username}\n");
                if let Err(e) = writer.write_all(connect_cmd.as_bytes()).await {
                    let _ = log_tx
                        .send(format!("SYS: CONNECTION_FAILED sending CONNECT: {e}"))
                        .await;
                    return;
                }
                if let Err(error) = writer.flush().await {
                    let _ = log_tx
                        .send(format!("SYS: CONNECTION_FAILED flushing CONNECT: {error}"))
                        .await;
                    return;
                }

                match timeout(Duration::from_secs(5), lines.next_line()).await {
                    Ok(Ok(Some(response))) => {
                        let _ = log_tx.send(format!("S: {response}")).await;

                        if response.starts_with("OK connected") {
                            let _ = log_tx.send("SYS: AUTH_SUCCESS".to_string()).await;
                        } else {
                            let _ = log_tx.send(format!("SYS: AUTH_FAILED {response}")).await;
                            return;
                        }
                    }
                    Ok(Ok(None)) => {
                        let _ = log_tx
                            .send(
                                "SYS: CONNECTION_FAILED server closed before authentication response"
                                    .to_string(),
                            )
                            .await;
                        return;
                    }
                    Ok(Err(error)) => {
                        let _ = log_tx
                            .send(format!("SYS: CONNECTION_FAILED reading authentication response: {error}"))
                            .await;
                        return;
                    }
                    Err(_) => {
                        let _ = log_tx
                            .send(
                                "SYS: CONNECTION_FAILED timed out waiting for authentication response"
                                    .to_string(),
                            )
                            .await;
                        return;
                    }
                }

                loop {
                    tokio::select! {
                        _ = &mut stop_rx => {
                            let _ = writer.write_all(b"QUIT\n").await;
                            let _ = writer.flush().await;
                            break;
                        }
                        line = lines.next_line() => {
                            match line {
                                Ok(Some(msg)) => {
                                    let _ = log_tx.send(format!("S: {msg}")).await;
                                }
                                _ => break,
                            }
                        }
                        Some(cmd) = cmd_rx.recv() => {
                            let formatted_cmd = format!("{cmd}\n");
                            if let Err(e) = writer.write_all(formatted_cmd.as_bytes()).await {
                                let _ = log_tx.send(format!("ERR: Send error: {e}")).await;
                                break;
                            }
                            if let Err(e) = writer.flush().await {
                                let _ = log_tx.send(format!("ERR: Flush error: {e}")).await;
                                break;
                            }
                        }
                    }
                }
            });
        });

        self.connected = false;
        self.connect_status = format!("Connecting as {}...", self.player_name);
    }

    pub fn disconnect_from_server(&mut self) {
        if let Some(shutdown_tx) = self.shutdown_tx.take() {
            let _ = shutdown_tx.send(());
        }

        self.cmd_tx = None;
        self.log.push("C: QUIT".to_string());
        self.connected = false;
        self.connect_status = "Disconnected".to_string();
    }

    pub fn queue_command(&mut self, line: &str) {
        if let Some(cmd_tx) = &self.cmd_tx {
            match cmd_tx.try_send(line.to_string()) {
                Ok(()) => {
                    self.log.push(format!("C: {line}"));
                }
                Err(e) => {
                    self.log
                        .push(format!("ERR: Failed to queue command '{line}': {e}"));
                }
            }
        } else {
            self.log
                .push("ERR: Not connected to the server".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_chat_events_to_their_scope() {
        let mut app = App::default();

        app.handle_network_message("S: EVT GLOBAL CHAT alice hello everyone".to_string());

        app.room_id = "room.square".to_string();
        app.handle_network_message("S: EVT ROOM CHAT bob room message".to_string());
        app.room_id = "room.tavern".to_string();
        app.handle_network_message("S: EVT ROOM CHAT dave tavern message".to_string());

        app.handle_network_message("S: EVT GROUP CHAT carol group message".to_string());

        assert_eq!(app.chat_global, ["alice: hello everyone"]);
        assert_eq!(
            app.room_chat_history
                .get("room.square")
                .map(Vec::as_slice)
                .unwrap_or_default(),
            ["bob: room message"]
        );
        assert_eq!(
            app.room_chat_history
                .get("room.tavern")
                .map(Vec::as_slice)
                .unwrap_or_default(),
            ["dave: tavern message"]
        );
        assert_eq!(app.chat_group, ["carol: group message"]);
        assert_eq!(app.log.len(), 4);
    }
}
