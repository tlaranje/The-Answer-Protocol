use crate::server::consts::*;
use crate::server::schemas::*;
use crate::server::utils::Storage;
use crate::*;
use ahash::{HashMap, HashMapExt};
use serde_json::json;
use std::cmp::{max, min};
use std::collections::{BinaryHeap, VecDeque};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

async fn auth_client(
    mut stream: TcpStream,
    client_addr: SocketAddr,
) -> Result<
    (
        OMCExportData,
        UnboundedSender<Response>,
        UnboundedReceiver<Response>,
        String,
        Box<Player>,
    ),
    String,
> {
    omw!(Txt (stream) <-- OK hello (proto=1));
    omlog!(INFO wire [-> {client_addr} ("OK hello proto=1")] { "ip": client_addr.to_string(), "line": "OK hello proto=1" });

    let (client_tx, mut client_rx) = mpsc::unbounded_channel::<Response>();
    let txs = TXS.get().unwrap();
    let mut username = String::new();

    oh_my_client! {
        [EXPORTABLE export_data, client_addr]
        stream --> {
            LOCK lock
            WRITER writer
            READ_CMD(data) {
                "CONNECT" => {
                    omlog!(INFO command [Client {client_addr} sent CONNECT {data}] { "ip": client_addr.to_string(), "command": "CONNECT", "args": data });
                    username.push_str(&data.to_lowercase());
                    if !is_valid_player_username!(username) {
                        omlog!(WARN abuse [Client {client_addr} supplied invalid username: ("'"{data}"'")] { "ip": client_addr.to_string(), "player": data, "reason": "invalid_username" });
                        omw!(Err [lock] (writer) <-- ERR_BAD_COMMAND);
                        username.clear();
                        continue;
                    }
                    request!(Connect (txs.auth) <-- client_tx.clone(), username.clone());
                }
            }
            QUIT {
                omlog!(INFO connection [Client {client_addr} disconnected during authentication phase] { "ip": client_addr.to_string(), "action": "disconnect" });
                return Err("client disconnected".to_string());
            }
            ERR(error) {
                omlog!(ERROR connection [Connection error with ({client_addr}): {error}] { "ip": client_addr.to_string(), "error": error.to_string() });
                omw!(Err (writer) <-- ERR_CONNECTION_FAILED);
                return Err(error.to_string());
            }
        }
        client_rx --> {
            Connected(data) => {
                omlog!(INFO connection [Client {client_addr} successfully authenticated as ("'"{username}"'")] { "ip": client_addr.to_string(), "player": username, "action": "auth_success" });
                export_data.1.set_username(username.clone());
                return Ok((export_data, client_tx, client_rx, username, data));
            }
            Err(err_msg) => {
                omw!(Raw [lock] (writer) <-- err_msg);
                username.clear()
            }
        }
        TIMEOUT 30 {
            omlog!(WARN abuse [Authentication timeout "(30s)" for client {client_addr}] { "ip": client_addr.to_string(), "reason": "auth_timeout" });
            omw!(Err (writer) <-- ERR_CONNECTION_FAILED);
            return Err("timed out".to_string());
        }
    }
}

#[allow(clippy::single_match)]
pub async fn player_actor(stream: TcpStream, client_addr: SocketAddr) {
    match auth_client(stream, client_addr).await {
        Ok((mut exported, tx, mut rx, username, player_data)) => {
            let mut player = *player_data;
            let txs = TXS.get().unwrap();
            let refs = NAMES_REFS.get().unwrap();
            omw!(Txt (exported.1) <-- OK connected);
            let mut players_count = 0_u64;
            let mut _group: Option<Group> = None;
            let mut group_is_leader = false;
            let mut group_invites: HashMap<String, Group> = HashMap::new();
            let mut defending = false;
            request!(Connect (txs.global) <-- tx.clone(), username.clone());
            let world = WORLD_FILE.get().unwrap();
            let items_def = &world.items;
            let quests_def = &world.quests;
            let base_hp = world.base_player_stats.hp;
            let mut room_def = world.rooms.get(player.room_id).unwrap();
            let mut room_tx = txs.rooms.get(player.room_id).unwrap();
            request!(Connect (room_tx) <-- tx.clone(), username.clone());
            oh_my_client! {
                [IMPORT exported]
                stream --> {
                    LOCK lock
                    WRITER writer
                    BEFORE_CMD {
                        let current = players_counter().load(Ordering::Relaxed);
                        if current != players_count {
                            players_count = current;
                            omw!(Txt (writer) <-- EVT STATS (players={players_count}));
                        }
                    }
                    READ_CMD(data) {
                        "CHAT" => {
                            split_once!(scope, msg = data);
                            if msg.is_empty() {
                                omw!(Err [lock] (writer) <-- ERR_BAD_COMMAND);
                                continue;
                            }
                            let scope = scope.to_string().to_uppercase();
                            match scope.as_str() {
                                "GLOBAL" => {
                                    omlog!(INFO chat ["[GLOBAL]" ("<"{username}">") {msg}] { "player": username, "scope": "GLOBAL", "message": msg });
                                    request!(Chat (txs.global) <-- username.clone(), msg.to_string());
                                    omw!(Txt [lock] (writer) <-- OK);
                                }
                                "ROOM" => {
                                    omlog!(INFO chat [("[ROOM:" {player.room_id} "]") ("<"{username}">") {msg}] { "player": username, "room": player.room_id, "scope": "ROOM", "message": msg });
                                    request!(Chat (room_tx) <-- username.clone(), msg.to_string());
                                    omw!(Txt [lock] (writer) <-- OK);
                                }
                                "GROUP" => {
                                    let Some(group) = _group.as_ref() else {
                                        omlog!(WARN response [Player ("'"{username}"'") attempted GROUP chat without being in a group] { "player": username, "error": "ERR_NOT_IN_GROUP" });
                                        omw!(Err [lock] (writer) <-- ERR_NOT_IN_GROUP);
                                        continue;
                                    };
                                    omlog!(INFO chat ["[GROUP]" ("<"{username}">") {msg}] { "player": username, "scope": "GROUP", "message": msg });
                                    if group.chat(&username, msg).await.is_none() {
                                        group.leave(&username).await;
                                        _group = None;
                                        group_is_leader = false;
                                        omw!(Err [lock] (writer) <-- ERR_NOT_IN_GROUP);
                                        continue;
                                    };
                                    omw!(Txt [lock] (writer) <-- OK);
                                }
                                _ => {
                                    omlog!(WARN response [Invalid CHAT scope ("'"{scope}"'") from player ("'"{username}"'")] { "player": username, "scope": scope, "error": "ERR_BAD_COMMAND" });
                                    omw!(Err [lock] (writer) <-- ERR_BAD_COMMAND);
                                }
                            }
                        }
                        "GROUP" => {
                            split_once!(subcmd, target = data);
                            match subcmd.to_uppercase().as_str() {
                                "CREATE" => {
                                    if !_group.is_none() {
                                        omlog!(WARN group [Player ("'"{username}"'") attempted to CREATE group while already in a group] { "player": username, "error": "ERR_ALREADY_IN_GROUP" });
                                        omw!(Err [lock] (writer) <-- ERR_ALREADY_IN_GROUP);
                                        continue;
                                    }
                                    _group = Some(Group::new(&username, &tx));
                                    group_invites.clear();
                                    group_is_leader = true;
                                    omlog!(INFO group [Player ("'"{username}"'") created new group] { "player": username, "action": "create_group" });
                                    omw!(Txt [lock] (writer) <-- OK (group={username}));
                                }
                                "INVITE" => {
                                    let target = target.to_lowercase();
                                    if !is_valid_player_username!(target) {
                                        omw!(Err [lock] (writer) <-- ERR_BAD_COMMAND);
                                        continue;
                                    }
                                    let Some(group) = _group.as_ref() else {
                                        omw!(Err [lock] (writer) <-- ERR_NOT_IN_GROUP);
                                        continue;
                                    };
                                    if !group_is_leader {
                                        omlog!(WARN group [Player ("'"{username}"'") attempted to INVITE without leader permissions] { "player": username, "error": "ERR_FORBIDDEN" });
                                        omw!(Err [lock] (writer) <-- ERR_FORBIDDEN);
                                        continue;
                                    };
                                    omlog!(INFO group [Player ("'"{username}"'") invited ("'"{target}"'") to group] { "leader": username, "target": target, "action": "invite" });
                                    request!(GroupInvite (txs.global) <-- tx.clone(), username.clone(), target, group.clone());
                                }
                                "KICK" => {
                                    let target = target.to_lowercase();
                                    let Some(group) = _group.as_ref() else {
                                        omw!(Err [lock] (writer) <-- ERR_NOT_IN_GROUP);
                                        continue;
                                    };
                                    if !group_is_leader {
                                        omw!(Err [lock] (writer) <-- ERR_FORBIDDEN);
                                        continue;
                                    }
                                    if !group.kick(&target).await {
                                        omw!(Err [lock] (writer) <-- ERR_PLAYER_NOT_FOUND);
                                        continue;
                                    }
                                    omlog!(INFO group [Player ("'"{username}"'") kicked ("'"{target}"'") from group] { "leader": username, "target": target, "action": "kick" });
                                    omw!(Txt [lock] (writer) <-- OK);
                                }
                                "JOIN" => {
                                    let leader = target.to_lowercase();
                                    if !is_valid_player_username!(leader) {
                                        omw!(Err [lock] (writer) <-- ERR_BAD_COMMAND);
                                        continue;
                                    }
                                    if !_group.is_none() {
                                        omw!(Err [lock] (writer) <-- ERR_ALREADY_IN_GROUP);
                                        continue;
                                    }
                                    let Some(group) = group_invites.remove(&leader) else {
                                        omlog!(WARN group [Player ("'"{username}"'") attempted to JOIN ("'"{leader}"'") without an invitation] { "player": username, "leader": leader, "error": "ERR_INVITE_REQUIRED" });
                                        omw!(Err [lock] (writer) <-- ERR_INVITE_REQUIRED);
                                        continue;
                                    };
                                    if group.join(&username, &tx).await.is_none() {
                                        omw!(Err [lock] (writer) <-- ERR_GROUP_NOT_FOUND);
                                        continue;
                                    };
                                    _group = Some(group);
                                    omlog!(INFO group [Player ("'"{username}"'") joined group led by ("'"{leader}"'")] { "player": username, "leader": leader, "action": "join_group" });
                                    omw!(Txt [lock] (writer) <-- OK (group={leader}));
                                    if let Some(group) = _group.as_ref() {
                                        let members = group.members().await.join(",");
                                        let _ = tx.send(Response::Evt(Arc::new(format!(
                                            "EVT GROUP MEMBERS leader={leader} members={members}"
                                        ))));
                                    }
                                }
                                "LEAVE" => {
                                    let Some(group) = _group.as_ref() else {
                                        omw!(Err [lock] (writer) <-- ERR_NOT_IN_GROUP);
                                        continue;
                                    };
                                    group.leave(&username).await;
                                    _group = None;
                                    group_is_leader = false;
                                    omlog!(INFO group [Player ("'"{username}"'") left group] { "player": username, "action": "leave_group" });
                                    omw!(Txt [lock] (writer) <-- OK);
                                }
                                _ => {
                                    omw!(Err [lock] (writer) <-- ERR_BAD_COMMAND);
                                }
                            }
                        }
                        "WHO" => {
                            omlog!(INFO command [Player ("'"{username}"'") queried WHO ("(" "count:" {players_count} ")")] { "player": username, "command": "WHO", "players_count": players_count });
                            omw!(Txt [lock] (writer) <-- OK (players={players_count}));
                        }
                        "PLAYERS" => {
                            request!(ListPlayers (txs.global) <-- tx.clone());
                        }
                        "LOOK" => {
                            omlog!(INFO command [Player ("'"{username}"'") queried LOOK in room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "command": "LOOK" });
                            request!(Look (room_tx) <-- tx.clone());
                        }
                        "MOVE" => {
                            let Some(new_room) = ({
                                 match data.to_uppercase().as_str() {
                                     "NORTH" => &room_def.exits.north,
                                     "EAST" => &room_def.exits.east,
                                     "WEST" => &room_def.exits.west,
                                     "SOUTH" => &room_def.exits.south,
                                     _ => &None,
                                 }
                            }) else {
                                omlog!(WARN world [Player ("'"{username}"'") invalid movement direction ("'"{data}"'") from room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "direction": data, "error": "ERR_NO_EXIT" });
                                omw!(Err [lock] (writer) <-- ERR_NO_EXIT);
                                continue;
                            };
                            omlog!(INFO world [Player ("'"{username}"'") moved from ("'"{player.room_id}"'") to ("'"{new_room}"'") ("(" "direction:" {data} ")")] { "player": username, "from_room": player.room_id, "to_room": new_room, "direction": data, "action": "move" });
                            omw!(Txt [lock] (writer) <-- OK (room={new_room}));
                            player.room_id = new_room;
                            defending = false;
                            request!(Disconnect (room_tx) <-- username.clone(), None);
                            room_def = world.rooms.get(player.room_id).unwrap();
                            room_tx = txs.rooms.get(player.room_id).unwrap();
                            request!(Connect (room_tx) <-- tx.clone(), username.clone());
                        }
                        "INVENTORY" => {
                            omlog!(INFO command [Player ("'"{username}"'") queried INVENTORY] { "player": username, "command": "INVENTORY" });
                            omw!(Txt [lock] (writer) <-- OK {player.inventory});
                        }
                        "SOULS" => {
                            omlog!(INFO command [Player ("'"{username}"'") queried SOULS] { "player": username, "command": "SOULS" });
                            omw!(Txt [lock] (writer) <-- OK {player.souls});
                        }
                        "TAKE" => {
                            unref_name_instance!(id = (refs.items)[data] => "item." ? [lock] writer <-- ERR_ITEM_NOT_FOUND);
                            omlog!(INFO world [Player ("'"{username}"'") attempting TAKE ("'"{id}"'") in room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "item": id, "command": "TAKE" });
                            request!(Take (room_tx) <-- tx.clone(), username.clone(), id.to_string());
                        }
                        "DROP" => {
                            unref_name_instance!(id = (refs.items)[data] => "item." ? [lock] writer <-- ERR_ITEM_NOT_IN_INVENTORY);
                            let Some(item) = player.inventory.remove(&id, 1) else {
                                omlog!(WARN world [Player ("'"{username}"'") failed DROP: item ("'"{id}"'") not in inventory] { "player": username, "item": id, "error": "ERR_ITEM_NOT_IN_INVENTORY" });
                                omw!(Err [lock] (writer) <-- ERR_ITEM_NOT_IN_INVENTORY);
                                continue;
                            };
                            omlog!(INFO world [Player ("'"{username}"'") dropped item ("'"{item}"'") in room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "item": item, "command": "DROP" });
                            request!(Drop (room_tx) <-- username.clone(), item);
                            omw!(Txt [lock] (writer) <-- OK (dropped={item}));
                        }
                        "TALK" => {
                            unref_name_instance!(id = (refs.npcs)[data] => "npc." ? [lock] writer <-- ERR_NPC_NOT_FOUND);
                            omlog!(INFO npc [Player ("'"{username}"'") talking to NPC ("'"{id}"'") in room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "npc": id, "command": "TALK" });
                            request!(Talk (room_tx) <-- tx.clone(), id.to_string());
                        }
                        "QUEST" => {
                            unref_name_instance!(id = (refs.npcs)[data] => "npc." ? [lock] writer <-- ERR_NPC_NOT_FOUND);
                            omlog!(INFO quest [Player ("'"{username}"'") queried QUEST from NPC ("'"{id}"'") in room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "npc": id, "command": "QUEST" });
                            request!(Quest (room_tx) <-- tx.clone(), id.to_string());
                        }
                        "QUESTS" => {
                            omlog!(INFO quest [Player ("'"{username}"'") queried QUESTS list] { "player": username, "command": "QUESTS" });
                            let mut status = Vec::new();
                            for (id, completed) in &player.quests {
                                let def = quests_def.get(*id).unwrap();
                                if *completed {
                                    status.push(json!({"quest_id": id, "def": def,  "status": "completed"}))
                                } else {
                                    let objectives = &def.objectives;
                                    let mut count = 0;
                                    for (id, amount) in objectives {
                                        if id.starts_with("item.") {
                                            if player.inventory.have(id.as_str(), *amount) {
                                                count += 1;
                                            }
                                        } else {
                                            if player.souls.have(id.as_str(), *amount) {
                                                count += 1;
                                            }
                                        }
                                    }
                                    status.push(json!({"quest_id": id, "status": "active", "def": def, "progress": f!(({count}/{objectives.len()}))}))
                                }
                            }
                            omw!(Txt [lock] (writer) <-- OK {json!(status)});
                        }
                        "COMPLETE_QUEST" => {
                            let Some((key, val)) = player.quests.get_key_value(data) else {
                                omlog!(WARN quest [Player ("'"{username}"'") failed COMPLETE_QUEST: quest ("'"{data}"'") not active] { "player": username, "quest": data, "error": "ERR_NO_QUEST_AVAILABLE" });
                                omw!(Err [lock] (writer) <-- ERR_NO_QUEST_AVAILABLE);
                                continue;
                            };
                            if *val {
                                omlog!(WARN quest [Player ("'"{username}"'") failed COMPLETE_QUEST: quest ("'"{data}"'") already completed] { "player": username, "quest": data, "error": "ERR_NO_QUEST_AVAILABLE" });
                                omw!(Err [lock] (writer) <-- ERR_NO_QUEST_AVAILABLE);
                                continue;
                            }
                            let def = &quests_def.get(*key).unwrap();
                            let objectives = &def.objectives;

                            let mut count = 0;
                            for (id, amount) in objectives {
                                if id.starts_with("item.") {
                                    if player.inventory.have(id.as_str(), *amount) {
                                        count += 1;
                                    }
                                } else {
                                    if player.souls.have(id.as_str(), *amount) {
                                        count += 1;
                                    }
                                }
                            }
                            if count != objectives.len() {
                                omlog!(WARN quest [Player ("'"{username}"'") failed COMPLETE_QUEST: insufficient objectives for ("'"{data}"'") ("(" {count} "/" {objectives.len()} ")")] { "player": username, "quest": data, "completed_objectives": count, "total_objectives": objectives.len(), "error": "ERR_INSUFFICIENT" });
                                omw!(Err [lock] (writer) <-- ERR_INSUFFICIENT);
                                continue;
                            }
                            player.quests.insert(key, true);
                            for (id, amount) in objectives {
                                if id.starts_with("item.") {
                                    player.inventory.remove(id.as_str(), *amount);
                                } else {
                                    player.souls.remove(id.as_str(), *amount);
                                }
                            }
                            if let Some(reward) = &def.reward {
                                for (id, amount) in reward {
                                    player.inventory.add(id, *amount);
                                }
                            }
                            omlog!(INFO quest [Player ("'"{username}"'") completed quest ("'"{data}"'") successfully] { "player": username, "quest": data, "action": "quest_completed", "reward": def.reward });
                            omw!(Txt [lock] (writer) <-- OK (complete_quest={data}));
                        }
                        "ACTIVATE_QUEST" => {
                            split_once!(quest, npc = data);
                            unref_name_instance!(id = (refs.npcs)[npc] => "npc." ? [lock] writer <-- ERR_NPC_NOT_FOUND);
                            omlog!(INFO quest [Player ("'"{username}"'") activating quest ("'"{quest}"'") from NPC ("'"{id}"'")] { "player": username, "quest": quest, "npc": id, "command": "ACTIVATE_QUEST" });
                            request!(ActivateQuest (room_tx) <-- tx.clone(), quest.to_string(), id.to_string());
                        }
                        "FORGET_QUEST" => {
                            if !player.quests.contains_key(data) {
                                omw!(Err [lock] (writer) <-- ERR_NO_QUEST_AVAILABLE);
                                continue;
                            }
                            player.quests.remove(data);
                            omlog!(INFO quest [Player ("'"{username}"'") abandoned quest ("'"{data}"'")] { "player": username, "quest": data, "action": "forget_quest" });
                            omw!(Txt [lock] (writer) <-- OK (forget_quest={data}));
                        }
                        "ATTACK" => {
                            unref_name_instance!(id = (refs.npcs)[data] => "npc." ? [lock] writer <-- ERR_NPC_NOT_FOUND);
                            let mut player_damage = world.base_player_stats.damage;
                            for (id, amount) in &player.inventory {
                                player_damage +=
                                    amount * items_def.get(*id).unwrap().damage.unwrap_or(0);
                            }
                            omlog!(INFO combat [Player ("'"{username}"'") attacked NPC ("'"{id}"'") in room ("'"{player.room_id}"'") ("(" "base damage:" {player_damage} ")")] { "player": username, "room": player.room_id, "npc": id, "player_damage": player_damage, "defending": defending, "command": "ATTACK" });
                            request!(Attack (room_tx) <-- tx.clone(), username.clone(), player_damage, defending, id.to_string());
                            defending = false;
                        }
                        "DEFEND" => {
                            defending = true;
                            omlog!(INFO combat [Player ("'"{username}"'") entered DEFENDING stance in room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "action": "defend" });
                            omw!(Txt [lock] (writer) <-- OK defending);
                            request!(Defend (room_tx) <-- username.clone());
                        }
                        "FLEE" => {
                            let Some(new_room) = ({
                                match data.to_uppercase().as_str() {
                                    "NORTH" => &room_def.exits.north,
                                    "EAST" => &room_def.exits.east,
                                    "WEST" => &room_def.exits.west,
                                    "SOUTH" => &room_def.exits.south,
                                    _ => &None,
                                }
                            }) else {
                                omlog!(WARN combat [Player ("'"{username}"'") tried to flee through invalid exit ("'"{data}"'") from room ("'"{player.room_id}"'")] { "player": username, "room": player.room_id, "direction": data, "error": "ERR_NO_EXIT" });
                                omw!(Err [lock] (writer) <-- ERR_NO_EXIT);
                                continue;
                            };
                            defending = false;
                            omlog!(INFO combat [Player ("'"{username}"'") fled from room ("'"{player.room_id}"'") to ("'"{new_room}"'") ("(" "direction:" {data} ")")] { "player": username, "from_room": player.room_id, "to_room": new_room, "direction": data, "action": "flee" });
                            request!(Flee (room_tx) <-- username.clone());
                            omw!(Txt [lock] (writer) <-- OK (room={new_room}));
                            player.room_id = new_room;
                            request!(Disconnect (room_tx) <-- username.clone(), None);
                            room_def = world.rooms.get(player.room_id).unwrap();
                            room_tx = txs.rooms.get(player.room_id).unwrap();
                            request!(Connect (room_tx) <-- tx.clone(), username.clone());
                        }
                        "HEAL" => {
                            unref_name_instance!(id = (refs.items)[data] => "item." ? [lock] writer <-- ERR_ITEM_NOT_IN_INVENTORY);
                            let Some(item) = player.inventory.remove(&id, 1) else {
                                omw!(Err [lock] (writer) <-- ERR_ITEM_NOT_IN_INVENTORY);
                                continue;
                            };
                            let heal = items_def.get(&id).unwrap().heal;
                            if heal.is_none() {
                                player.inventory.add(item, 1);
                                omlog!(WARN combat [Player ("'"{username}"'") tried to HEAL with "non-healing" item ("'"{id}"'")] { "player": username, "item": id, "error": "ERR_NOT_A_HEALING_ITEM" });
                                omw!(Err [lock] (writer) <-- ERR_NOT_A_HEALING_ITEM);
                                continue;
                            }
                            player.hp = min(base_hp, player.hp + heal.unwrap());
                            omlog!(INFO combat [Player ("'"{username}"'") used healing item ("'"{id}"'") ("(" {player.hp} "/" {base_hp} ")")] { "player": username, "item": id, "hp": player.hp, "max_hp": base_hp, "action": "heal" });
                            request!(Heal (room_tx) <-- username.clone());
                            omw!(Txt [lock] (writer) <-- OK {json!({"hp": player.hp, "max_hp": base_hp, "status": (if defending {"defending"} else {"healthy"})})});
                        }
                        "STATUS" => {
                            omlog!(INFO command [Player ("'"{username}"'") queried STATUS ("(" "HP:" {player.hp} "/" {base_hp} ")")] { "player": username, "hp": player.hp, "max_hp": base_hp, "command": "STATUS" });
                            omw!(Txt [lock] (writer) <-- OK {json!({"hp": player.hp, "max_hp": base_hp, "status": (if defending {"defending"} else {"healthy"})})});
                        }
                    }
                    ERR(error)
                    {
                        omlog!(WARN error [HandleClient error for ("'"{username}"'") ("(" {client_addr} ")"): {error}]);
                        omw!(Err (writer) <-- ERR_CONNECTION_FAILED);
                    }
                    FINALLY {
                        omlog!(INFO connection [Player ("'"{username}"'") disconnected ("(" {client_addr} ")"), cleaning up session state] { "player": username, "ip": client_addr.to_string(), "action": "disconnect" });
                        request!(Disconnect (room_tx) <-- username.clone(), None);
                        request!(Disconnect (txs.global) <-- username.clone(), None);
                        request!(Disconnect (txs.auth) <-- username.clone(), Some(Box::new(player)));
                        if let Some(group) = _group.as_ref() {
                            let _ = group.leave(&username).await;
                        };
                        return;
                    }
                }
             rx --> {
                Take(item) => {
                    player.inventory.add(item, 1);
                    omlog!(INFO world [Player ("'"{username}"'") acquired item ("'"{item}"'") in inventory] { "player": username, "item": item, "action": "inventory_add" });
                    omw!(Txt [lock] (writer) <-- OK (taken={item}));
                }
                Talk(npc, diags) => {
                    let index = *player.dialog_instances.get(npc).unwrap_or(&0);
                    player.dialog_instances.insert(npc, (index + 1) % diags.len());
                    omlog!(INFO npc [Player ("'"{username}"'") received dialogue from NPC ("'"{npc}"'")] { "player": username, "npc": npc, "dialogue_index": index });
                    omw!(Txt [lock] (writer) <-- OK {diags[index]});
                }
                Quest(ids) => {
                    let mut quests = HashMap::new();
                    for id in ids {
                        if player.quests.get(id.as_str()) != Some(&true) {
                            quests.insert(id, quests_def.get(id).unwrap());
                        }
                    }
                    if quests.is_empty() {
                        omlog!(WARN quest [Player ("'"{username}"'") has no quests available from this NPC: all already completed] { "player": username, "error": "ERR_NO_QUEST_AVAILABLE" });
                        omw!(Err [lock] (writer) <-- ERR_NO_QUEST_AVAILABLE);
                        continue;
                    }
                    omlog!(INFO quest [Player ("'"{username}"'") received quest list: ({format!("{:?}", quests.keys().collect::<Vec<_>>())})] { "player": username, "quests": quests.keys().collect::<Vec<_>>() });
                    omw!(Txt [lock] (writer) <-- OK {json!(quests)});
                }
                ActivateQuest(id) => {
                    let (key, def) = quests_def.get_key_value(&id).unwrap();
                    if player.quests.contains_key(key.as_str()) {
                        omlog!(WARN quest [Player ("'"{username}"'") failed to activate quest ("'"{id}"'"): already active/completed] { "player": username, "quest": id, "error": "ERR_NO_QUEST_AVAILABLE" });
                        omw!(Err [lock] (writer) <-- ERR_NO_QUEST_AVAILABLE);
                        continue;
                    }
                    if let Some(prereqs) = &def.prerequisites
                        && !prereqs.iter().all(|p| player.quests.get(p.as_str()) == Some(&true))
                    {
                        omlog!(WARN quest [Player ("'"{username}"'") failed to activate quest ("'"{id}"'"): prerequisites not met] { "player": username, "quest": id, "prerequisites": prereqs, "error": "ERR_NO_QUEST_AVAILABLE" });
                        omw!(Err [lock] (writer) <-- ERR_NO_QUEST_AVAILABLE);
                        continue;
                    }
                    player.quests.insert(key, false);
                    omlog!(INFO quest [Player ("'"{username}"'") activated quest ("'"{id}"'")] { "player": username, "quest": id, "action": "quest_activated" });
                    omw!(Txt [lock] (writer) <-- OK (activate_quest={id}));
                }
                GroupInvite(leader_tx, leader, group) => {
                    if !_group.is_none() {
                        respond!(Err (leader_tx) <-- ERR_ALREADY_IN_GROUP);
                        continue;
                    }
                    omlog!(INFO group [Player ("'"{username}"'") received group invite from ("'"{leader}"'")] { "player": username, "leader": leader, "action": "invite_received" });
                    omw!(Txt (writer) <-- EVT GROUP INVITE {leader});
                    group_invites.insert(leader, group);
                    respond!(Ok (leader_tx) <-- OK);
                }
                GroupKicked(_) => {
                    _group = None;
                    group_invites.clear();
                    group_is_leader = false;
                    omw!(Txt (writer) <-- EVT GROUP KICKED);
                }
                Attack(npc, target_hp, npc_damage, player_damage) => {
                    if target_hp == 0 {
                        player.souls.add(npc, 1);
                        omlog!(INFO combat [Player ("'"{username}"'") defeated NPC ("'"{npc}"'") in combat!] { "player": username, "npc": npc, "status": "victory", "damage_dealt": player_damage });
                        omw!(Txt [lock] (writer) <-- OK {json!({"attacker_hp": player.hp, "target_hp": 0, "damage": player_damage, "status": "victory"})});
                        continue;
                    }
                    player.hp -= npc_damage;
                    if player.hp > 0 {
                        omlog!(INFO combat [Combat round: player ("'"{username}"'") ("(" "HP:" {player.hp} ")") vs NPC ("'"{npc}"'") ("(" "HP:" {target_hp} ")")] { "player": username, "npc": npc, "player_hp": player.hp, "target_hp": target_hp, "damage_dealt": player_damage, "damage_taken": npc_damage, "status": "combat" });
                        omw!(Txt [lock] (writer) <-- OK {json!({"attacker_hp": player.hp, "target_hp": target_hp, "damage": player_damage, "status": "combat"})});
                        continue;
                    }
                    omlog!(INFO combat [Player ("'"{username}"'") was defeated by NPC ("'"{npc}"'") and respawned at ("'"{world.base_player_stats.respawn_room}"'")] { "player": username, "npc": npc, "status": "defeated", "respawn_room": world.base_player_stats.respawn_room });
                    omw!(Txt [lock] (writer) <-- OK {json!({"attacker_hp": 0, "target_hp": target_hp, "damage": player_damage, "status": "defeated"})});
                    request!(DeathPlayer (room_tx) <-- username.clone(), npc);
                    player.hp = (base_hp as f64 * world.base_player_stats.respawn_hp_ratio) as i64;
                    player.room_id = &world.base_player_stats.respawn_room;
                    defending = false;
                    request!(Disconnect (room_tx) <-- username.clone(), None);
                    room_def = world.rooms.get(player.room_id).unwrap();
                    room_tx = txs.rooms.get(player.room_id).unwrap();
                    request!(Connect (room_tx) <-- tx.clone(), username.clone());
                }
                Evt(data) => {
                    omw!(Data (writer) <-- data);
                }
                Ok(data) => {
                    omw!(Data [lock] (writer) <-- data);
                }
                Err(err_msg) => {
                    omw!(Raw [lock] (writer) <-- err_msg);
                }
             }
             TIMEOUT 5 {
                let current = players_counter().load(Ordering::Relaxed);
                if current != players_count {
                    players_count = current;
                    omw!(Txt (writer) <-- EVT STATS (players={players_count}));
                }
             }
            }
        }
        Err(_) => {}
    }
}

pub async fn auth_actor(mut rx: UnboundedReceiver<Request>) {
    omlog!(DEBUG debug [Auth actor started]);
    let mut connected_players: HashMap<String, UnboundedSender<Response>> = HashMap::new();
    let mut players_offline: HashMap<String, Player> = HashMap::new();
    let world = WORLD_FILE.get().unwrap();
    let start_room = &world.base_player_stats.start_room;
    let base_hp = &world.base_player_stats.hp;
    while let Some(request) = rx.recv().await {
        match request {
            Request::Connect(tx, username) => {
                if connected_players.contains_key(&username) || username.is_empty() {
                    omlog!(WARN auth [Authentication rejected: username ("'"{username}"'") is already in use] { "player": username, "error": "ERR_NAME_IN_USE" });
                    respond!(Err (tx) <-- ERR_NAME_IN_USE);
                    continue;
                }
                respond!(Connected (tx) <-- players_offline.remove(&username).map(Box::new).unwrap_or_else(|| {
                    Box::new(Player {
                        room_id: start_room,
                        hp: *base_hp,
                        dialog_instances: HashMap::new(),
                        inventory: Storage::new(),
                        souls: Storage::new(),
                        quests: HashMap::new(),
                    })
                }));
                connected_players.insert(username, tx);
            }
            Request::Disconnect(username, data) => {
                connected_players.remove(&username);
                if let Some(player) = data {
                    omlog!(INFO auth [Player ("'"{username}"'") disconnected, state saved offline] { "player": username, "action": "auth_save_state" });
                    players_offline.insert(username, *player);
                }
            }
            _ => {}
        }
    }
}

pub async fn room_actor(mut rx: UnboundedReceiver<Request>, room_id: &str) {
    omlog!(DEBUG debug [Room {room_id} actor started]);
    let mut connected_players: HashMap<String, UnboundedSender<Response>> = HashMap::new();
    let mut instances: HashMap<&str, VecDeque<String>> = HashMap::new();
    let mut npcs_stats: HashMap<String, i64> = HashMap::new();

    let world = WORLD_FILE.get().unwrap();
    let items_def = &world.items;
    let npcs_def = &world.npcs;
    let room_def = world.rooms.get(room_id).unwrap();

    let mut items_spawned: HashMap<String, i64> = HashMap::new();
    let mut respawn_scheduler: BinaryHeap<RespawnInstance> = BinaryHeap::new();

    let timer = Instant::now();

    let mut next_instance_seq: u64 = 1;
    let mut new_instance_id = |id: &str| {
        let _id = format!("{}#{}", id, next_instance_seq);
        next_instance_seq += 1;
        _id
    };

    if let Some(spawns) = &room_def.spawns {
        for (id, amount) in spawns {
            for _ in 0..*amount {
                spawn_instance!((instances, items_def => items_spawned, npcs_def => npcs_stats) += new_instance_id(id));
            }
        }
    }

    loop {
        let now_ms = timer.elapsed().as_millis();
        while let Some(respawn) = respawn_scheduler.peek() {
            if respawn.at <= now_ms {
                let respawn = respawn_scheduler.pop().unwrap();
                spawn_instance!((instances, items_def => items_spawned, npcs_def => npcs_stats) += new_instance_id(respawn.id));
                omlog!(INFO world [Respawned entity ("'"{respawn.id}"'") in room ("'"{room_id}"'")] { "room": room_id, "entity": respawn.id, "action": "respawn" });
                respond!(Evt [connected_players] <-- ROOM RESPAWN {respawn.id});
            } else {
                break;
            }
        }

        let next_duration = respawn_scheduler.peek().map(|respawn| {
            let now_ms = timer.elapsed().as_millis();
            if respawn.at > now_ms {
                std::time::Duration::from_millis((respawn.at - now_ms) as u64)
            } else {
                std::time::Duration::from_millis(0)
            }
        });

        let request = match next_duration {
            Some(duration) => {
                tokio::select! {
                    req = rx.recv() => match req {
                        Some(r) => r,
                        None => break,
                    },
                    _ = tokio::time::sleep(duration) => {
                        continue;
                    }
                }
            }
            None => match rx.recv().await {
                Some(r) => r,
                None => break,
            },
        };

        match request {
            Request::Connect(tx, username) => {
                connected_players.insert(username.clone(), tx);
                omlog!(INFO world [Player ("'"{username}"'") entered room ("'"{room_id}"'")] { "room": room_id, "player": username, "action": "presence_enter" });
                respond!(Evt [connected_players] ~ username <-- ROOM PRESENCE ENTER {username});
            }
            Request::Disconnect(username, _) => {
                connected_players.remove(&username);
                omlog!(INFO world [Player ("'"{username}"'") left room ("'"{room_id}"'")] { "room": room_id, "player": username, "action": "presence_leave" });
                respond!(Evt [connected_players] <-- ROOM PRESENCE LEAVE {username});
            }
            Request::Chat(username, msg) => {
                omlog!(INFO chat [("[ROOM:"{room_id}"]") ("<"{username}">") {msg}] { "room": room_id, "player": username, "scope": "ROOM", "message": msg });
                respond!(Evt [connected_players] ~ username <-- ROOM CHAT {username} {msg});
            }
            Request::Take(tx, username, item) => {
                oh_my_instances!(item = (instances)[item] ? tx <-- ERR_ITEM_NOT_FOUND);
                let instance_id = instances.get_mut(item).unwrap().pop_front().unwrap();
                if let Some(ms) = items_spawned.remove(&instance_id) {
                    respawn_scheduler.push(RespawnInstance {
                        id: item,
                        at: timer.elapsed().as_millis() + (ms as u128),
                    });
                }
                omlog!(INFO world [Player ("'"{username}"'") took item ("'"{item}"'") from room ("'"{room_id}"'")] { "room": room_id, "player": username, "item": item, "action": "take" });
                respond!(Take (tx) <-- item);
                respond!(Evt [connected_players] ~ username <-- ROOM TAKE {username} {item});
            }
            Request::Drop(username, item) => {
                instances
                    .entry(item)
                    .or_default()
                    .push_back(new_instance_id(item));
                omlog!(INFO world [Player ("'"{username}"'") dropped item ("'"{item}"'") in room ("'"{room_id}"'")] { "room": room_id, "player": username, "item": item, "action": "drop" });
                respond!(Evt [connected_players] ~ username <-- ROOM DROP {username} {item});
            }
            Request::Talk(tx, npc) => {
                oh_my_instances!(npc = (instances)[npc] ? tx <-- ERR_NPC_NOT_FOUND);
                omlog!(INFO npc [Player interacted with NPC ("'"{npc}"'") in room ("'"{room_id}"'")] { "room": room_id, "npc": npc, "action": "talk" });
                respond!(Talk (tx) <-- npc, &npcs_def.get(npc).unwrap().dialogue);
            }
            Request::Quest(tx, npc) => {
                oh_my_instances!(npc = (instances)[npc] ? tx <-- ERR_NPC_NOT_FOUND);
                let def = npcs_def.get(npc).unwrap();
                let Some(quests) = &def.quests else {
                    respond!(Err (tx) <-- ERR_NO_QUEST_AVAILABLE);
                    continue;
                };
                if quests.is_empty() {
                    respond!(Err (tx) <-- ERR_NO_QUEST_AVAILABLE);
                    continue;
                }
                omlog!(INFO quest [Quest offered by NPC ("'"{npc}"'") in room ("'"{room_id}"'")] { "room": room_id, "npc": npc, "quests": quests });
                respond!(Quest (tx) <-- quests);
            }
            Request::ActivateQuest(tx, quest, npc) => {
                oh_my_instances!(npc = (instances)[npc] ? tx <-- ERR_NPC_NOT_FOUND);
                let def = npcs_def.get(npc).unwrap();
                let Some(quests) = &def.quests else {
                    respond!(Err (tx) <-- ERR_NO_QUEST_AVAILABLE);
                    continue;
                };
                if !quests.contains(&quest) {
                    respond!(Err (tx) <-- ERR_NO_QUEST_AVAILABLE);
                    continue;
                }
                omlog!(INFO quest [Quest ("'"{quest}"'") requested from NPC ("'"{npc}"'") in room ("'"{room_id}"'")] { "room": room_id, "npc": npc, "quest": quest, "action": "activate_quest" });
                respond!(ActivateQuest (tx) <-- quest);
            }
            Request::Defend(username) => {
                respond!(Evt [connected_players] ~ username <-- ROOM DEFENDING {username});
            }
            Request::Flee(username) => {
                respond!(Evt [connected_players] ~ username <-- ROOM FLED {username});
            }
            Request::Heal(username) => {
                respond!(Evt [connected_players] ~ username <-- ROOM HEALING {username});
            }
            Request::DeathPlayer(username, npc) => {
                omlog!(INFO combat [Player ("'"{username}"'") killed by NPC ("'"{npc}"'") in room ("'"{room_id}"'")] { "room": room_id, "player": username, "npc": npc, "action": "player_killed" });
                respond!(Evt [connected_players] ~ username <-- ROOM DEATH_PLAYER {username} {npc});
            }
            Request::Look(tx) => {
                let mut items = Vec::new();
                let mut npcs = Vec::new();
                let mut hostile_npcs = Vec::new();
                for (id, arr) in &instances {
                    if id.starts_with("item.") {
                        for _ in 0..arr.len() {
                            items.push(id);
                        }
                    } else {
                        for _ in 0..arr.len() {
                            npcs.push(id);
                            if npcs_def
                                .get(*id)
                                .is_some_and(|npc| npc.hostile == Some(true))
                            {
                                hostile_npcs.push(id);
                            }
                        }
                    }
                }
                respond!(Ok (tx) <-- OK {json!({
                    "room": {
                        "id": room_id,
                        "name": &room_def.name,
                        "description": &room_def.description,
                        "exits": &room_def.exits
                    },
                    "players": connected_players.keys().collect::<Vec<_>>(),
                    "items": items,
                    "npcs": npcs,
                    "hostile_npcs": hostile_npcs,
                })});
            }
            Request::Attack(tx, username, mut player_damage, defending, npc) => {
                oh_my_instances!(key = (instances)[npc] ? tx <-- ERR_NPC_NOT_FOUND);
                let def = npcs_def.get(key).unwrap();
                if def.hostile.is_none() || !def.hostile.unwrap() {
                    omlog!(WARN combat [Player ("'"{username}"'") attempted attack on "non-hostile" NPC ("'"{key}"'") in room ("'"{room_id}"'")] { "room": room_id, "player": username, "npc": key, "error": "ERR_NPC_NOT_HOSTILE" });
                    respond!(Err (tx) <-- ERR_NPC_NOT_HOSTILE);
                    continue;
                }
                player_damage = max(1, player_damage - def.stats.defense.unwrap_or(0));
                let vec = instances.get_mut(key).unwrap();
                let instance_id = vec.front().unwrap();
                let instance_rmd_hp = *npcs_stats.get(instance_id).unwrap() - player_damage;
                if instance_rmd_hp > 0 {
                    let npc_atk = max(0, def.stats.attack.unwrap_or(0));
                    let npc_damage = if defending { npc_atk / 2 } else { npc_atk };
                    npcs_stats.insert(instance_id.clone(), instance_rmd_hp);
                    omlog!(INFO combat [Combat in room ("'"{room_id}"'"): ("'"{username}"'") dealt {player_damage} dmg to NPC ("'"{key}"'") ("(" "remaining target HP:" {instance_rmd_hp} ")")] { "room": room_id, "player": username, "npc": key, "damage_dealt": player_damage, "target_hp": instance_rmd_hp, "status": "combat" });
                    respond!(Evt [connected_players] ~ username <-- ROOM COMBAT {key} {instance_rmd_hp} {player_damage} {username});
                    respond!(Attack (tx) <-- key, instance_rmd_hp, npc_damage, player_damage);
                } else {
                    npcs_stats.remove(&vec.pop_front().unwrap()).unwrap();
                    if let Some(ms) = def.respawn_delay_ms {
                        respawn_scheduler.push(RespawnInstance {
                            id: key,
                            at: timer.elapsed().as_millis() + (ms as u128),
                        });
                    }
                    omlog!(INFO combat [Combat in room ("'"{room_id}"'"): NPC ("'"{key}"'") was defeated by player ("'"{username}"'")] { "room": room_id, "player": username, "npc": key, "action": "npc_defeated", "respawn_ms": def.respawn_delay_ms });
                    respond!(Evt [connected_players] ~ username <-- ROOM DEATH_NPC {key} {username});
                    respond!(Attack (tx) <-- key, 0, 0, player_damage);
                }
            }
            _ => {}
        }
    }
}

pub async fn global_actor(mut rx: UnboundedReceiver<Request>) {
    let counter = players_counter();
    let mut connected_players: HashMap<String, UnboundedSender<Response>> = HashMap::new();
    omlog!(DEBUG debug [Global actor started]);
    while let Some(request) = rx.recv().await {
        match request {
            Request::Connect(tx, username) => {
                connected_players.insert(username.clone(), tx);
                let total = connected_players.len() as u64;
                counter.store(total, Ordering::Relaxed);
                omlog!(INFO global [Global registry: player ("'"{username}"'") joined ("(" "total online:" {total} ")")] { "player": username, "online_count": total, "action": "player_join" });
            }
            Request::ListPlayers(tx) => {
                let mut players: Vec<&String> = connected_players.keys().collect();
                players.sort();
                let payload = serde_json::to_string(&players)
                    .expect("serializing connected player names should not fail");
                let _ = tx.send(Response::Ok(Arc::new(format!("OK PLAYERS {payload}"))));
            }
            Request::Disconnect(username, _) => {
                connected_players.remove(&username);
                let total = connected_players.len() as u64;
                counter.store(total, Ordering::Relaxed);
                omlog!(INFO global [Global registry: player ("'"{username}"'") left ("(" "total online:" {total} ")")] { "player": username, "online_count": total, "action": "player_leave" });
            }
            Request::Chat(username, msg) => {
                respond!(Evt [connected_players] ~ username <-- GLOBAL CHAT {username} {msg});
            }
            Request::GroupInvite(tx, username, target_username, group) => {
                try_get_let! {
                    target_tx = connected_players[&target_username] ! {
                        omlog!(WARN group [Group invite failed: target player ("'"{target_username}"'") not found] { "leader": username, "target": target_username, "error": "ERR_PLAYER_NOT_FOUND" });
                        respond!(Err (tx) <-- ERR_PLAYER_NOT_FOUND);
                    };
                }
                respond!(GroupInvite (target_tx) <-- tx, username, group);
            }
            _ => {}
        }
    }
}
