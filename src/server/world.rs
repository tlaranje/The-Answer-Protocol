use crate::logger::LOG_RESOLVE;
use crate::*;
use crate::{clis::Config, error_prefixed_id, is_valid_identifier, is_valid_prefixed_id};
use ahash::{HashMap, HashMapExt, HashSet, HashSetExt};
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use std::borrow::Cow;
use std::{collections::VecDeque, fs::File};
use validator::{Validate, ValidationError};

macro_rules! ErrVal {
    ($err:expr) => {
        Err(ValidationError::new("").with_message(Cow::from($err)))
    };
}

macro_rules! validators_fn {
    ($($name:ident($input:ident : $tp:ty) $val:block),+) => {
        $(
            fn $name($input: $tp) -> Result<(), ValidationError> {
                $val
            }
        )+
    };
}

macro_rules! validators_struct {
    ($($name:ident { $($key:ident : $tp:ty $([$($tks:tt)*])?),* }),+) => {
        $(
            #[skip_serializing_none]
            #[derive(Serialize, Deserialize, Validate)]
            #[serde(deny_unknown_fields)]
            pub struct $name {
                $(
                    $(#[validate($($tks)*)])?
                    pub $key:$tp,
                )*
            }
        )+
    };
}

macro_rules! push_invalids {
    ($($push_to:tt += ( $vec:ident : $iter:tt  => $data:expr )),+) => {
        $(if !$iter.is_empty() {
            let mut $vec: Vec<_> = $iter.into_iter().collect();
            $vec.sort_unstable();
            $push_to.push($data);
        })+
    };
}

fn duplicate_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut dups: HashSet<&str> = HashSet::new();
    for name in names {
        if !seen.insert(name.to_lowercase()) {
            dups.insert(name);
        }
    }
    let mut dups: Vec<&str> = dups.into_iter().collect();
    dups.sort_unstable();
    dups
}

fn name_ref_conflicts(items: &HashMap<String, Item>, npcs: &HashMap<String, Npc>) -> Vec<String> {
    let mut reserved: HashMap<&str, Vec<&str>> = HashMap::new();
    for id in items.keys().chain(npcs.keys()) {
        let Some(suffix) = id.strip_prefix("item.").or_else(|| id.strip_prefix("npc.")) else {
            continue;
        };
        reserved.entry(suffix).or_default().push(id);
    }

    let mut conflicts: HashSet<String> = HashSet::new();
    for (id, name) in items
        .iter()
        .map(|(id, item)| (id.as_str(), item.name.as_str()))
        .chain(
            npcs.iter()
                .map(|(id, npc)| (id.as_str(), npc.name.as_str())),
        )
    {
        let key = name.to_lowercase();
        let Some(targets) = reserved.get(key.as_str()) else {
            continue;
        };
        for target in targets {
            if *target != id {
                conflicts.insert(format!(
                    "'{}' (name '{}') conflicts with ref '{} -> {}'",
                    id, name, key, target
                ));
            }
        }
    }

    let mut conflicts: Vec<String> = conflicts.into_iter().collect();
    conflicts.sort_unstable();
    conflicts
}

validators_fn! {
    non_blank_string(x: &str) {
        if !x.trim().is_empty() {
            Ok(())
        } else {
            ErrVal!("is empty or consists only of whitespace characters")
        }
    },
    count_map_valid(x: &HashMap<String, i64>) {
        let mut invalid: Vec<&str> = Vec::new();
        for (k, v) in x {
            if *v < 1 {
                invalid.push(k);
            }
        }
        if invalid.is_empty() {
            return Ok(());
        }
        invalid.sort_unstable();
        ErrVal!(format!(
            "counts must be greater than or equal to 1 (invalid: [{}])",
            invalid.join(", ")
        ))
    },
    item_name_valid_hashmap(x: &HashMap<String, Item>) {
        let mut invalid: Vec<&str> = Vec::new();
        for k in x.keys() {
            if !is_valid_prefixed_id!(k, "item.") {
                invalid.push(k);
            }
        }
        if invalid.is_empty() {
            return Ok(());
        }
        invalid.sort_unstable();
        ErrVal!(format!(
            "{}: [{}]",
            error_prefixed_id!("items", "item."),
            invalid.join(", ")
        ))
    },
    item_respawn_requires_obtainable(x: &HashMap<String, Item>) {
        let mut invalid: Vec<&str> = Vec::new();
        for (k, v) in x {
            if !v.obtainable && v.respawn_delay_ms.is_some() {
                invalid.push(k);
            }
        }
        if invalid.is_empty() {
            return Ok(());
        }
        invalid.sort_unstable();
        ErrVal!(format!(
            "items with obtainable: false cannot have respawn_delay_ms: [{}]",
            invalid.join(", ")
        ))
    },
    item_obtainable_valid_len(x: &HashMap<String, Item>) {
        let mut obtainable: Vec<&str> = Vec::new();
        for (k, v) in x {
            if v.obtainable {
                obtainable.push(k);
                if obtainable.len() == 2 {
                    return Ok(());
                }
            }
        }
        obtainable.sort_unstable();
        ErrVal!(format!(
            "need to have at least 2 obtainable items (found {}: [{}])",
            obtainable.len(),
            obtainable.join(", ")
        ))
    },
    npc_role_valid_len(x: &HashMap<String, Npc>) {
        let mut set = HashSet::new();
        for v in x.values() {
            set.insert(&v.role);
            if set.len() == 3 {
                return Ok(());
            }
        }
        let mut roles: Vec<String> = set.iter().map(|r| format!("{:?}", r)).collect();
        roles.sort_unstable();
        ErrVal!(format!(
            "need to have at least 3 distinct npc roles (found {}: [{}])",
            set.len(),
            roles.join(", ")
        ))
    },
    room_name_unique(x: &HashMap<String, Room>) {
        let dups = duplicate_names(x.values().map(|v| v.name.as_str()));
        if dups.is_empty() {
            return Ok(());
        }
        ErrVal!(format!(
            "names must be unique (duplicates: [{}])",
            dups.join(", ")
        ))
    },
    item_name_unique(x: &HashMap<String, Item>) {
        let dups = duplicate_names(x.values().map(|v| v.name.as_str()));
        if dups.is_empty() {
            return Ok(());
        }
        ErrVal!(format!(
            "names must be unique (duplicates: [{}])",
            dups.join(", ")
        ))
    },
    npc_name_unique(x: &HashMap<String, Npc>) {
        let dups = duplicate_names(x.values().map(|v| v.name.as_str()));
        if dups.is_empty() {
            return Ok(());
        }
        ErrVal!(format!(
            "names must be unique (duplicates: [{}])",
            dups.join(", ")
        ))
    },
    quest_name_unique(x: &HashMap<String, Quest>) {
        let dups = duplicate_names(x.values().map(|v| v.name.as_str()));
        if dups.is_empty() {
            return Ok(());
        }
        ErrVal!(format!(
            "names must be unique (duplicates: [{}])",
            dups.join(", ")
        ))
    }
}

validators_struct! {
    Exits {
        north: Option<String>,
        east: Option<String>,
        west: Option<String>,
        south: Option<String>
    },
    BasePlayerStats {
        start_room: String,
        respawn_room: String,
        hp: i64 [range(min = 1)],
        respawn_hp_ratio: f64 [range(min = 0.0, max = 1.0)],
        damage: i64 [range(min = 1)]
    },
    Room {
        name: String [custom(function = "non_blank_string")],
        description: String [custom(function = "non_blank_string")],
        exits: Exits,
        spawns: Option<HashMap<String, i64>> [
            custom(function = "count_map_valid"),
            length(min = 1)
        ]
    },
    Item {
        name: String [custom(function = "non_blank_string")],
        description: String [custom(function = "non_blank_string")],
        obtainable: bool,
        damage: Option<i64> [range(min = 1)],
        heal: Option<i64> [range(min = 1)],
        respawn_delay_ms: Option<i64> [
            range(min = 0, message = "must be non-negative")
        ]
    },
    NpcStats {
        hp: i64 [range(min = 1)],
        attack: Option<i64> [range(min = 0)],
        defense: Option<i64> [range(min = 0)]
    },
    Npc {
        name: String [custom(function = "non_blank_string")],
        description: String [custom(function = "non_blank_string")],
        role: NpcRole,
        dialogue: Vec<String> [length(min = 1)],
        stats: NpcStats [nested],
        quests: Option<Vec<String>>,
        hostile: Option<bool>,
        respawn_delay_ms: Option<i64> [
            range(min = 0, message = "must be non-negative")
        ]
    },
    Quest {
        name: String [custom(function = "non_blank_string")],
        description: String [custom(function = "non_blank_string")],
        objectives: HashMap<String, i64> [
            length(min = 1),
            custom(function = "count_map_valid")
        ],
        reward: Option<HashMap<String, i64>> [
            custom(function = "count_map_valid"),
            length(min = 1)
        ],
        prerequisites: Option<Vec<String>> [length(min = 1)]
    },
    WorldFile {
        base_player_stats: BasePlayerStats [nested],
        rooms: HashMap<String, Room> [
            nested,
            length(min = 8, message = "need to have at least 8 rooms"),
            custom(function = "room_name_unique")
        ],
        items: HashMap<String, Item> [
            nested,
            length(min = 4, message = "need to have at least 4 items"),
            custom(function = "item_name_valid_hashmap"),
            custom(function = "item_obtainable_valid_len"),
            custom(function = "item_respawn_requires_obtainable"),
            custom(function = "item_name_unique")
        ],
        npcs: HashMap<String, Npc> [
            nested,
            custom(function = "npc_role_valid_len"),
            custom(function = "npc_name_unique")
        ],
        quests: HashMap<String, Quest> [
            nested,
            length(min = 2, message = "need to have at least 2 quests"),
            custom(function = "quest_name_unique")
        ]
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum NpcRole {
    Dialogue,
    QuestGiver,
    Enemy,
    Merchant,
}

impl WorldFile {
    pub fn load(config: &Config) -> WorldFile {
        let (world, world_from) = (config.world.clone(), config.world_from.clone());

        let file = match File::open(&world) {
            Ok(v) => v,
            Err(e) => {
                omlog_sync!(ERROR error [Error opening the world file ("'"{world}"'"){world_from}: {e}]);
                std::process::exit(1);
            }
        };

        let world_file: WorldFile = match yaml_serde::from_reader(file) {
            Ok(v) => v,
            Err(e) => {
                omlog_sync!(ERROR error [Error loading the world file ("'"{world}"'"){world_from}: {e}]);
                std::process::exit(1);
            }
        };

        fn invalid_world(err: String, world: &str, world_from: &str) {
            omlog_sync!(ERROR error [Invalid world file ("'"{world}"'"){world_from}: {err}]);
            std::process::exit(1);
        }

        match world_file.validate() {
            Ok(_) => (),
            Err(e) => invalid_world(e.to_string(), &world, &world_from),
        };

        let rooms = &world_file.rooms;
        let start = &world_file.base_player_stats.start_room;
        let respawn = &world_file.base_player_stats.respawn_room;

        let items = &world_file.items;
        let npcs = &world_file.npcs;
        let quests = &world_file.quests;

        let conflicts = name_ref_conflicts(items, npcs);
        if !conflicts.is_empty() {
            invalid_world(
                format!(
                    "names conflicting with reserved id refs: {}",
                    conflicts.join(", ")
                ),
                &world,
                &world_from,
            );
        }

        if !rooms.contains_key(start) {
            invalid_world(
                format!("starting room '{}' was not defined", start),
                &world,
                &world_from,
            );
        }
        if !rooms.contains_key(respawn) {
            invalid_world(
                format!("respawn room '{}' was not defined", respawn),
                &world,
                &world_from,
            );
        }
        let mut invalids: Vec<String> = Vec::new();
        for (from, room) in rooms {
            let mut entry_invalids: Vec<String> = Vec::new();
            if !is_valid_prefixed_id!(from, "room.") {
                entry_invalids.push(error_prefixed_id!("rooms", "room.").to_string());
            }
            if let Some(map) = &room.spawns {
                let mut undefined_items: HashSet<&str> = HashSet::new();
                let mut undefined_npcs: HashSet<&str> = HashSet::new();
                let mut unknown: HashSet<&str> = HashSet::new();
                for key in map.keys() {
                    if key.starts_with("item.") {
                        if !items.contains_key(key) {
                            undefined_items.insert(key);
                        }
                    } else if key.starts_with("npc.") {
                        if !npcs.contains_key(key) {
                            undefined_npcs.insert(key);
                        }
                    } else {
                        unknown.insert(key);
                    }
                }
                push_invalids! {
                    entry_invalids += (vec: undefined_items => format!("spawn items undefined: [{}]", vec.join(", "))),
                    entry_invalids += (vec: undefined_npcs => format!("spawn npcs undefined: [{}]", vec.join(", "))),
                    entry_invalids += (vec: unknown => format!("spawns unknown prefix: [{}]", vec.join(", ")))
                }
            }
            let mut loopback_exits: HashSet<String> = HashSet::new();
            let mut undefined_exits: HashSet<String> = HashSet::new();
            for (exit_str, exit) in [
                ("north", &room.exits.north),
                ("east", &room.exits.east),
                ("west", &room.exits.west),
                ("south", &room.exits.south),
            ] {
                if let Some(room) = exit {
                    if from == room {
                        loopback_exits.insert(exit_str.to_string());
                    } else if !rooms.contains_key(room) {
                        undefined_exits.insert(format!("(exit '{}': '{}')", exit_str, room));
                    }
                }
            }
            push_invalids! {
                entry_invalids += (vec: loopback_exits => format!("loopback exits: [{}]", vec.join(", "))),
                entry_invalids += (vec: undefined_exits => format!("exits undefined: [{}]", vec.join(", "))),
                invalids += (vec: entry_invalids => format!("'{}': {{{}}}", from, vec.join(", ")))
            }
        }

        if !invalids.is_empty() {
            invalids.sort_unstable();
            invalid_world(
                format!("invalid rooms: {}", invalids.join(", ")),
                &world,
                &world_from,
            );
        }

        let mut invalids: Vec<String> = Vec::new();
        for (from, npc) in npcs {
            let mut entry_invalids: Vec<String> = Vec::new();

            if !is_valid_prefixed_id!(from, "npc.") {
                entry_invalids.push(error_prefixed_id!("npcs", "npc.").to_string());
            }

            if let Some(arr) = &npc.quests {
                let mut undefineds: HashSet<&str> = HashSet::new();
                let mut dups: HashSet<&str> = HashSet::new();
                let mut vals: HashSet<&str> = HashSet::new();
                for val in arr {
                    if !quests.contains_key(val) {
                        undefineds.insert(val);
                    } else if !vals.insert(val) {
                        dups.insert(val);
                    }
                }
                push_invalids! {
                    entry_invalids += (vec: undefineds => format!("quests undefined: [{}]", vec.join(", "))),
                    entry_invalids += (vec: dups =>  format!("quests duplicate: [{}]", vec.join(", ")))
                }
            }
            push_invalids! {
                invalids += (vec: entry_invalids => format!("'{}': {{{}}}", from, vec.join(", ")))
            }
        }

        if !invalids.is_empty() {
            invalids.sort_unstable();
            invalid_world(
                format!("invalid npcs: {}", invalids.join(", ")),
                &world,
                &world_from,
            );
        }

        let mut spawned_items: HashSet<&str> = HashSet::new();
        let mut spawned_npcs: HashSet<&str> = HashSet::new();
        for room in rooms.values() {
            if let Some(map) = &room.spawns {
                for key in map.keys() {
                    if key.starts_with("item.") {
                        spawned_items.insert(key);
                    } else if key.starts_with("npc.") {
                        spawned_npcs.insert(key);
                    }
                }
            }
        }

        let mut reward_sources: HashMap<&str, HashSet<&str>> = HashMap::new();
        for (quest_id, quest) in quests {
            if let Some(map) = &quest.reward {
                for key in map.keys() {
                    reward_sources
                        .entry(key.as_str())
                        .or_default()
                        .insert(quest_id);
                }
            }
        }

        let mut invalids: Vec<String> = Vec::new();
        for (from, quest) in quests {
            let mut entry_invalids: Vec<String> = Vec::new();

            if !is_valid_identifier!(from) {
                entry_invalids.push(
                    "quests must contain only lowercase letters, digits, underscores, and maximum 32 characters"
                        .to_string(),
                );
            }

            if let Some(arr) = &quest.prerequisites {
                let mut undefineds: HashSet<&str> = HashSet::new();
                let mut dups: HashSet<&str> = HashSet::new();
                let mut vals: HashSet<&str> = HashSet::new();
                for val in arr {
                    if !quests.contains_key(val) {
                        undefineds.insert(val);
                    } else if !vals.insert(val) {
                        dups.insert(val);
                    }
                }
                push_invalids! {
                    entry_invalids += (vec: undefineds => format!("prerequisite quests undefined: [{}]", vec.join(", "))),
                    entry_invalids += (vec: dups =>  format!("prerequisite quests duplicate: [{}]", vec.join(", ")))
                }
            }

            if let Some(map) = &quest.reward {
                let mut undefineds: HashSet<&str> = HashSet::new();
                let mut not_items: HashSet<&str> = HashSet::new();
                for key in map.keys() {
                    if !key.starts_with("item.") {
                        not_items.insert(key);
                    } else if !items.contains_key(key) {
                        undefineds.insert(key);
                    }
                }
                push_invalids! {
                    entry_invalids += (vec: undefineds => format!("reward items undefined: [{}]", vec.join(", "))),
                    entry_invalids += (vec: not_items => format!("rewards may only contain items: [{}]", vec.join(", ")))
                }
            }

            let mut undefined_items: HashSet<&str> = HashSet::new();
            let mut unobtainable_items: HashSet<&str> = HashSet::new();
            let mut undefined_npcs: HashSet<&str> = HashSet::new();
            let mut non_hostile_npcs: HashSet<&str> = HashSet::new();
            let mut not_spawned_npcs: HashSet<&str> = HashSet::new();
            let mut non_respawnable_npcs: HashSet<&str> = HashSet::new();
            let mut unknown: HashSet<&str> = HashSet::new();
            for target in quest.objectives.keys() {
                if target.starts_with("item.") {
                    match items.get(target) {
                        Some(item) => {
                            let spawnable = spawned_items.contains(target.as_str())
                                && item.respawn_delay_ms.is_some();
                            let rewardable = match reward_sources.get(target.as_str()) {
                                Some(srcs) => srcs.iter().any(|src| *src != from.as_str()),
                                None => false,
                            };
                            if !spawnable && !rewardable {
                                unobtainable_items.insert(target);
                            }
                        }
                        None => {
                            undefined_items.insert(target);
                        }
                    }
                } else if target.starts_with("npc.") {
                    match npcs.get(target) {
                        Some(npc) => {
                            if npc.hostile != Some(true) {
                                non_hostile_npcs.insert(target);
                            } else if !spawned_npcs.contains(target.as_str()) {
                                not_spawned_npcs.insert(target);
                            } else if npc.respawn_delay_ms.is_none() {
                                non_respawnable_npcs.insert(target);
                            }
                        }
                        None => {
                            undefined_npcs.insert(target);
                        }
                    }
                } else {
                    unknown.insert(target);
                }
            }

            push_invalids! {
                entry_invalids += (vec: undefined_items => format!("objectives items undefined: [{}]", vec.join(", "))),
                entry_invalids += (vec: unobtainable_items => format!("objectives items unobtainable (not spawned with respawn_delay_ms nor rewarded by another quest): [{}]", vec.join(", "))),
                entry_invalids += (vec: undefined_npcs => format!("objectives npcs undefined: [{}]", vec.join(", "))),
                entry_invalids += (vec: non_hostile_npcs => format!("objectives npcs must be hostile (hostile: true): [{}]", vec.join(", "))),
                entry_invalids += (vec: not_spawned_npcs => format!("objectives npcs not spawned in any room: [{}]", vec.join(", "))),
                entry_invalids += (vec: non_respawnable_npcs => format!("objectives npcs missing respawn_delay_ms: [{}]", vec.join(", "))),
                entry_invalids += (vec: unknown =>  format!("objectives unknown prefix: [{}]", vec.join(", "))),
                invalids += (vec: entry_invalids => format!("'{}': {{{}}}", from, vec.join(", ")))
            }
        }

        if !invalids.is_empty() {
            invalids.sort_unstable();
            invalid_world(
                format!("invalid quests: {}", invalids.join(", ")),
                &world,
                &world_from,
            );
        }

        let mut invalids: Vec<String> = Vec::new();
        for start in quests.keys() {
            let mut stack: Vec<&str> = Vec::new();
            stack.push(start);
            let mut states: HashMap<&str, usize> = HashMap::new();
            states.insert(start, 0);
            'outer: while !stack.is_empty() {
                let current = *stack.last().unwrap();
                if let Some(prereqs) = &quests.get(current).unwrap().prerequisites {
                    let i = *states.get(current).unwrap();
                    if i >= prereqs.len() {
                        stack.pop();
                        states.insert(current, 0);
                        continue 'outer;
                    }
                    let quest_id = &prereqs[i];
                    states.insert(current, i + 1);
                    if let Some(quest_i) = states.get(quest_id.as_str()) {
                        if *quest_i != 0 {
                            invalids.push(start.to_string());
                            break 'outer;
                        }
                    } else {
                        stack.push(quest_id);
                        states.insert(quest_id, 0);
                    }
                } else {
                    stack.pop();
                }
            }
        }

        if !invalids.is_empty() {
            invalids.sort_unstable();
            invalid_world(
                format!(
                    "quests with prerequisites containing a cycle: [{}]",
                    invalids.join(", ")
                ),
                &world,
                &world_from,
            );
        }

        let mut queue: VecDeque<(&str, &str)> = VecDeque::new();
        queue.push_back((start, start));
        let mut visited: HashSet<&str> = HashSet::new();
        visited.insert(start);
        let mut has_cycle: bool = false;
        while !queue.is_empty() {
            let (current, from) = queue.pop_front().unwrap();
            let room = rooms.get(current).unwrap();
            let mut inserted: HashSet<&str> = HashSet::new();
            for room_id in [
                &room.exits.north,
                &room.exits.east,
                &room.exits.west,
                &room.exits.south,
            ]
            .into_iter()
            .flatten()
            {
                if visited.insert(room_id) {
                    inserted.insert(room_id);
                    queue.push_back((room_id, current));
                } else if room_id != from && !inserted.contains(room_id.as_str()) {
                    has_cycle = true;
                }
            }
        }

        let mut orphans_rooms: Vec<&str> = Vec::new();
        for room in rooms.keys() {
            if !visited.contains(room.as_str()) {
                orphans_rooms.push(room);
            }
        }
        if !orphans_rooms.is_empty() {
            orphans_rooms.sort_unstable();
            invalid_world(
                format!(
                    "following rooms are not being used/are not reachable from the start: {}",
                    orphans_rooms.join(", ")
                ),
                &world,
                &world_from,
            );
        }

        if !has_cycle {
            invalid_world(
                "world must contain at least one cycle (found none)".to_string(),
                &world,
                &world_from,
            );
        }

        world_file
    }
}
