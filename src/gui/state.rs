use eframe::egui::{Align2, Color32, Pos2, Vec2, vec2};
use serde::Deserialize;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::time::Instant;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::sync::oneshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectiveKind {
    Defeat,
    Collect,
    Unknown,
}

impl ObjectiveKind {
    pub fn from_target(target: &str) -> Self {
        match target.split('.').next().unwrap_or("") {
            "npc" => ObjectiveKind::Defeat,
            "item" => ObjectiveKind::Collect,
            _ => ObjectiveKind::Unknown,
        }
    }

    pub fn verb(&self) -> &'static str {
        match self {
            ObjectiveKind::Defeat => "Defeat",
            ObjectiveKind::Collect => "Collect",
            ObjectiveKind::Unknown => "Obtain",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct QuestInfo {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub objectives: HashMap<String, u32>,
    #[serde(default)]
    pub reward: HashMap<String, u32>,
    #[serde(default)]
    pub npc_id: String,
    #[serde(default)]
    pub is_completed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChatTab {
    Global,
    Room,
    Group,
}

#[derive(Debug, Clone, Default)]
pub struct GroupData {
    pub leader: String,
    pub players: Vec<String>,
}

pub struct App {
    // Connection
    pub connected: bool,
    pub server_addr: String,
    pub player_name: String,
    pub connect_status: String,

    pub cmd_tx: Option<Sender<String>>,
    pub tx: Sender<String>,
    pub _rx: Receiver<String>,
    pub shutdown_tx: Option<oneshot::Sender<()>>,

    // Pending actions
    pub npc_action: Option<String>,
    pub item_action: Option<String>,
    pub group_action: Option<String>,
    pub move_action: Option<String>,
    pub quest_action: Option<String>,

    // Room state
    pub room_id: String,
    pub room_name: String,
    pub room_description: String,
    pub room_exits: Vec<String>,
    pub room_players: Vec<String>,
    pub world_players: Vec<String>,
    pub room_items: Vec<String>,
    pub room_npcs: Vec<String>,
    pub room_hostile_npcs: Vec<String>,
    pub room_available_quests: Vec<QuestInfo>,
    pub pending_npc_queries: VecDeque<String>,

    // Quests
    pub selected_available_quest: Option<QuestInfo>,
    pub quests: HashMap<String, QuestInfo>,

    // Player / world
    pub inventory: Vec<String>,
    pub server_players: usize,
    pub hp: Option<i64>,
    pub max_hp: Option<i64>,

    // Status message (toast/notification)
    pub status_text: (String, f32, Color32, Align2, Vec2),
    pub status_timer: Option<Instant>,

    // Chat
    pub chat_tab: ChatTab,
    pub chat_global: Vec<String>,
    pub room_chat_history: HashMap<String, Vec<String>>,
    pub chat_group: Vec<String>,
    pub chat_input: String,

    // Log
    pub log: Vec<String>,

    // Input fields
    pub item_input: String,
    pub npc_input: String,
    pub quest_input: String,

    //Group
    pub group_name: Option<String>,
    pub groups: HashMap<String, GroupData>,
    pub group_input: String,

    // UI: exit popup menu
    pub exit_menu_open: bool,
    pub exit_menu_pos: Option<Pos2>,
    pub exit_menu_id: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let (tx, _rx) = channel(32);

        Self {
            connected: false,
            server_addr: "127.0.0.2:4242".to_string(),
            player_name: "player1".to_string(),
            connect_status: "Not connected".to_string(),

            cmd_tx: None,
            tx,
            _rx,
            shutdown_tx: None,

            npc_action: Some("TALK".to_string()),
            item_action: Some("TAKE".to_string()),
            group_action: Some("CREATE".to_string()),
            move_action: Some("".to_string()),
            quest_action: Some("".to_string()),

            room_id: "".to_string(),
            room_name: "".to_string(),
            room_description: "".to_string(),
            room_exits: Vec::new(),
            room_players: Vec::new(),
            world_players: Vec::new(),
            room_items: Vec::new(),
            room_npcs: Vec::new(),
            room_hostile_npcs: Vec::new(),
            room_available_quests: Vec::new(),
            pending_npc_queries: VecDeque::new(),
            selected_available_quest: None,

            inventory: Vec::new(),
            server_players: 0,
            hp: Some(100),
            max_hp: Some(100),
            status_text: (
                String::new(),
                20.0,
                Color32::WHITE,
                Align2::CENTER_TOP,
                vec2(0.0, 10.0),
            ),
            status_timer: None,
            quests: HashMap::new(),
            chat_tab: ChatTab::Global,
            chat_global: Vec::new(),
            room_chat_history: HashMap::new(),
            chat_group: Vec::new(),
            chat_input: String::new(),
            log: Vec::new(),
            item_input: String::new(),
            npc_input: String::new(),
            quest_input: String::new(),

            group_name: None,
            groups: HashMap::new(),
            group_input: String::new(),

            exit_menu_open: false,
            exit_menu_pos: None,
            exit_menu_id: None,
        }
    }
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::default()
    }
}
