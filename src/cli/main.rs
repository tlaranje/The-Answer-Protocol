use owo_colors::OwoColorize;
use serde::Deserialize;
use std::fmt::Write as FmtWrite;

#[derive(Deserialize)]
struct StatusResponse {
    hp: i64,
    max_hp: i64,
    status: String,
}
#[derive(Deserialize)]
struct CombatResponse {
    attacker_hp: i64,
    target_hp: i64,
    damage: i64,
    status: String,
}
#[derive(Deserialize)]
struct QuestResponse {
    quest_id: String,
    description: String,
    reward: String,
    status: String,
}
#[derive(Deserialize)]
struct RoomDetails {
    name: String,
    description: String,
    exits: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
struct RoomResponse {
    room: RoomDetails,
    players: Vec<String>,
    items: Vec<String>,
    npcs: Vec<String>,
}

#[derive(Deserialize)]
struct QuestProgress {
    quest_id: String,
    status: String,
    progress: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ServerResponse {
    Status(StatusResponse),
    Combat(CombatResponse),
    Quest(QuestResponse),
    Room(RoomResponse),
    Inventory(Vec<String>),
    Quests(Vec<QuestProgress>),
}

pub fn format_line(receive_text: &str, last_cmd: Option<&str>) -> String {
    let clean_text = receive_text.trim();

    if clean_text == "OK []" {
        let mut output = String::new();

        if let Some(cmd) = last_cmd {
            if cmd == "QUESTS" {
                let separator = "==".repeat(20);
                let _ = writeln!(output, "{}", separator.on_yellow());
                let title = format!("{:^40}", "Quests");
                let _ = writeln!(output, "{}", title.black().on_yellow().bold());
                let _ = writeln!(output, "{}", separator.on_yellow());
                let _ = writeln!(output, "\nNo active quests.");
                return output;
            } else if cmd == "INVENTORY" {
                let separator = "==".repeat(20);
                let _ = writeln!(output, "{}", separator.on_green());
                let title = format!("{:^40}", "Inventory");
                let _ = writeln!(output, "{}", title.black().on_green().bold());
                let _ = writeln!(output, "{}", separator.on_green());
                let _ = writeln!(output, "\nItems: EMPTY");
                return output;
            }
        }

        let separator = "==".repeat(20);
        let _ = writeln!(output, "{}", separator);
        let _ = writeln!(output, "Empty ");
        let _ = writeln!(output, "{}", separator);
        return output;
    }

    if clean_text.starts_with("OK {") || clean_text.starts_with("OK [") {
        if let Ok(j_parsed) = serde_json::from_str::<ServerResponse>(&clean_text[3..]) {
            return match j_parsed {
                ServerResponse::Status(data) => status_parse(&data),
                ServerResponse::Combat(data) => attacker_parse(&data),
                ServerResponse::Quest(data) => quest_parse(&data),
                ServerResponse::Room(data) => room_parse(&data),
                ServerResponse::Inventory(data) => inventory_parse(&data),
                ServerResponse::Quests(data) => quest_list_parse(&data),
            };
        }
    } else if clean_text.starts_with("EVT ") {
        return event_parse(clean_text);
    } else if clean_text.starts_with("OK") {
        let parsed = simple_ok_parse(clean_text, last_cmd);
        if !parsed.is_empty() {
            return parsed;
        }
    } else if clean_text.starts_with("ERR ") {
        return error_parse(clean_text);
    }
    format!("{}\n", clean_text)
}

fn event_parse(clean_text: &str) -> String {
    let parts: Vec<&str> = clean_text.splitn(5, ' ').collect();

    match parts.as_slice() {
        ["EVT", "ROOM", "CHAT", username, message] => format!(
            "{}-{}: {}\n",
            "Chat[ROOM]".black().on_white(),
            username.green().bold(),
            message.cyan()
        ),
        ["EVT", "GLOBAL", "CHAT", username, message] => format!(
            "{}-{}: {}\n",
            "Chat[GLOBAL]".black().on_white(),
            username.green().bold(),
            message.cyan()
        ),
        ["EVT", "GROUP", "CHAT", username, message] => format!(
            "{}-{}: {}\n",
            "Chat[GROUP]".black().on_white(),
            username.green().bold(),
            message.cyan()
        ),
        ["EVT", "ROOM", "PRESENCE", "ENTER", username] => format!(
            "{}-{} entered the room\n",
            "[ROOM]".black().on_white(),
            username.green().bold()
        ),
        ["EVT", "ROOM", "PRESENCE", "LEAVE", username] => format!(
            "{}-{} left the room\n",
            "[ROOM]".black().on_white(),
            username.green().bold()
        ),
        ["EVT", "GROUP", "JOIN", username] => format!(
            "{}-{} joined the group\n",
            "[GROUP]".black().on_white(),
            username.green().bold()
        ),
        ["EVT", "GROUP", "INVITE", leader] => format!(
            "{}-{} invited you to join the group\n",
            "[GROUP]".black().on_white(),
            leader.green().bold()
        ),
        ["EVT", "GROUP", "LEAVE", username] => format!(
            "{}-{} left the group\n",
            "[GROUP]".black().on_white(),
            username.green().bold()
        ),
        ["EVT", "STATS", stats] => {
            let count = stats.split('=').nth(1).unwrap_or(stats);
            format!(
                "{}-{} players on the server\n",
                "[STATUS]".black().on_white(),
                count.green().bold()
            )
        }

        _ => clean_text.to_string(),
    }
}

fn quest_parse(text: &QuestResponse) -> String {
    let separator = "==".repeat(20);
    let mut output = String::new();
    let _ = writeln!(output, "{}", separator.on_magenta());
    let title = format!("{:^40}", "Quest Details");
    let _ = writeln!(output, "{}", title.black().on_magenta().bold());
    let _ = writeln!(output, "{}\n", separator.on_magenta());

    let _ = writeln!(output, "ID: {}", text.quest_id);
    let _ = writeln!(output, "Description: {}", text.description);
    let _ = writeln!(output, "Reward: {}", text.reward);
    let _ = writeln!(output, "Status: {}\n", text.status);
    output
}

fn quest_list_parse(quests: &[QuestProgress]) -> String {
    let separator = "==".repeat(20);
    let mut output = String::new();
    let _ = writeln!(output, "{}", separator.on_magenta());
    let title = format!("{:^40}", "Quests");
    let _ = writeln!(output, "{}", title.black().on_magenta().bold());
    let _ = writeln!(output, "{}\n", separator.on_magenta());

    if quests.is_empty() {
        let _ = writeln!(output, "No active quests.\n");
    } else {
        for quest in quests {
            if let Some(ref p) = quest.progress {
                let _ = writeln!(
                    output,
                    "- [{}] {} (Progress: {})",
                    quest.status, quest.quest_id, p
                );
            } else {
                let _ = writeln!(output, "- [{}] {}", quest.status, quest.quest_id);
            }
        }
        let _ = writeln!(output);
    }
    output
}

fn room_parse(text: &RoomResponse) -> String {
    let mut available_exits = Vec::new();
    for direction in text.room.exits.keys() {
        available_exits.push(direction.clone());
    }

    let mut available_items = Vec::new();
    for item in &text.items {
        available_items.push(item.replace("item.", ""));
    }

    let mut available_npc = Vec::new();
    for npc in &text.npcs {
        available_npc.push(npc.replace("npc.", ""));
    }

    let available_players = &text.players;

    let separator = "==".repeat(20);
    let mut output = String::new();
    let _ = writeln!(output, "{}", separator.on_green());
    let _ = writeln!(output, "{:^40}", text.room.name.black().on_green().bold());
    let _ = writeln!(output, "{}\n", separator.on_green());
    let _ = writeln!(output, "{}", text.room.description);

    if !available_items.is_empty() {
        let _ = write!(output, "\nItems: {}", available_items.join(", "));
    }
    if !available_npc.is_empty() {
        let _ = write!(output, "\nNPCs: {}", available_npc.join(", "));
    }
    if !available_players.is_empty() {
        let _ = write!(output, "\nPlayers here: {}", available_players.join(", "));
    }

    let _ = writeln!(
        output,
        "\n\nExits: {}\n",
        available_exits.join(", ").green().bold()
    );
    output
}

fn inventory_parse(items: &[String]) -> String {
    let mut available_items = Vec::new();
    for item in items {
        available_items.push(item.replace("item.", ""));
    }
    let separator = "==".repeat(20);
    let mut output = String::new();
    let _ = writeln!(output, "{}", separator.on_green());
    let title = format!("{:^40}", "Inventory");
    let _ = writeln!(output, "{}", title.black().on_green().bold());
    let _ = writeln!(output, "{}", separator.on_green());

    if available_items.is_empty() {
        let _ = writeln!(output, "\nItems: EMPTY\n");
    } else {
        let _ = writeln!(output, "\nItems: {}\n", available_items.join(", "));
    }
    output
}

fn status_parse(text: &StatusResponse) -> String {
    let separator = "==".repeat(20);
    let mut output = String::new();
    let _ = writeln!(output, "{}", separator.on_blue());
    let title = format!("{:^40}", "Status");
    let _ = writeln!(output, "{}", title.black().on_blue().bold());
    let _ = writeln!(output, "{}\n", separator.on_blue());

    let _ = writeln!(output, "HP: {}/{}", text.hp, text.max_hp);
    let _ = writeln!(output, "Status: {}\n", text.status);
    output
}

fn attacker_parse(text: &CombatResponse) -> String {
    let separator = "==".repeat(20);
    let mut output = String::new();
    let _ = writeln!(output, "{}", separator.on_red());
    let title = format!("{:^40}", "Combat Log");
    let _ = writeln!(output, "{}", title.black().on_red().bold());
    let _ = writeln!(output, "{}\n", separator.on_red());

    let _ = writeln!(output, "Attacker HP: {}", text.attacker_hp);
    let _ = writeln!(output, "Target HP: {}", text.target_hp);
    let _ = writeln!(output, "Damage: {}", text.damage);
    let _ = writeln!(output, "Status: {}\n", text.status);
    output
}

pub fn show_help() -> String {
    let width = 68;
    let empty_line = format!("{:width$}", " ", width = width);

    let mut output = String::new();
    let _ = writeln!(output);

    let _ = writeln!(output, "{}", empty_line.black().on_yellow());

    let title = format!("{:^width$}", "Help / Available Commands", width = width);
    let _ = writeln!(output, "{}", title.black().on_yellow().bold());

    let _ = writeln!(output, "{}", empty_line.black().on_yellow());

    let commands = [
        ("HELP", "- Show this help message"),
        ("LOOK", "- Look around the room"),
        ("MOVE <dir>", "- Move to adjacent room (e.g., north, south)"),
        ("TAKE <item>", "- Pick up an item"),
        ("DROP <item>", "- Drop an item"),
        ("INVENTORY", "- Check your items"),
        ("TALK <npc>", "- Talk to an NPC"),
        ("ATTACK <npc>", "- Attack an NPC"),
        ("STATUS", "- Check your HP and status"),
        ("QUEST <npc>", "- Request a quest from an NPC"),
        ("QUESTS", "- View your active quests"),
        (
            "CHAT <scope> <msg>",
            "- Send message (scope: GLOBAL, ROOM, GROUP)",
        ),
        ("WHO", "- Show online players count"),
        (
            "GROUP <cmd>",
            "- Group commands (CREATE, INVITE, JOIN, LEAVE)",
        ),
        ("QUIT", "- Exit the game"),
    ];

    for (cmd, desc) in commands {
        let cmd_padded = format!("  {:<19}", cmd);
        let desc_padded = format!("{:<47}", desc);

        let _ = writeln!(
            output,
            "{}{}",
            cmd_padded.black().bold().on_yellow(),
            desc_padded.black().on_yellow()
        );
    }

    let _ = writeln!(output, "{}\n", empty_line.black().on_yellow());

    output
}

fn simple_ok_parse(clean_text: &str, last_cmd: Option<&str>) -> String {
    let content = clean_text.strip_prefix("OK").unwrap_or(clean_text).trim();

    if content.starts_with("taken=") {
        let item = content.split('=').nth(1).unwrap_or("").replace("item.", "");
        format!("You picked up: {}\n\n", item.bold())
    } else if content.starts_with("dropped=") {
        let item = content.split('=').nth(1).unwrap_or("").replace("item.", "");
        format!("You dropped: {}\n\n", item.bold())
    } else if content.starts_with("room=") {
        let room = content.split('=').nth(1).unwrap_or("");
        format!("You moved to room: {}\n\n", room.bold())
    } else if content.starts_with("players=") {
        let count = content.split('=').nth(1).unwrap_or("");
        format!("Players online: {}\n\n", count.bold())
    } else if content.starts_with("group=") {
        let group_msg = content.split('=').nth(1).unwrap_or("");
        format!("Group info: {}\n\n", group_msg.bold())
    } else if content.is_empty() {
        if let Some(cmd) = last_cmd
            && cmd.starts_with("CHAT")
        {
            return format!("{}\n\n", "Message sent".cyan());
        }
        String::new()
    } else if !content.contains('=') {
        if let Some(cmd) = last_cmd
            && cmd.starts_with("TALK")
        {
            return format!("NPC says: {}\n\n", content.yellow());
        }
        format!("Server: {}\n\n", content)
    } else {
        String::new()
    }
}

fn error_parse(clean_text: &str) -> String {
    let parts: Vec<&str> = clean_text.splitn(3, ' ').collect();
    let msg = if parts.len() >= 3 {
        let err_code = parts[1];
        let err_msg = parts[2].replace("_", " ");

        let formatted_msg = err_msg.to_lowercase();
        let mut chars = formatted_msg.chars();
        let final_msg = match chars.next() {
            None => String::new(),
            Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
        };

        format!("[Error {}] {}", err_code, final_msg)
    } else {
        format!("[Error] {}", clean_text.trim_start_matches("ERR "))
    };
    format!("{}\n\n", msg.white().on_red().bold())
}
