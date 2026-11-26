use crate::server::schemas::*;
use crate::server::world::*;
use std::sync::{OnceLock, atomic::AtomicU64};

pub static WORLD_FILE: OnceLock<WorldFile> = OnceLock::new();
pub static NAMES_REFS: OnceLock<NamesRef> = OnceLock::new();
pub static TXS: OnceLock<Transmitters> = OnceLock::new();
pub static PLAYERS_COUNTER: OnceLock<AtomicU64> = OnceLock::new();

pub fn players_counter() -> &'static AtomicU64 {
    PLAYERS_COUNTER.get_or_init(|| AtomicU64::new(0))
}

#[macro_export]
macro_rules! CONFIG_WORLD {
    ("env") => {
        "TAP_WORLD"
    };
    ("default") => {
        "data/world.yaml"
    };
}

#[macro_export]
macro_rules! CONFIG_HOST {
    ("env") => {
        "TAP_HOST"
    };
    ("default") => {
        "127.0.0.2"
    };
}

#[macro_export]
macro_rules! CONFIG_PORT {
    ("env") => {
        "TAP_PORT"
    };
    ("default") => {
        "4242"
    };
}

#[macro_export]
macro_rules! CONFIG_LOG_FORMAT {
    ("env") => {
        "TAP_LOG_FORMAT"
    };
    ("default") => {
        "text"
    };
}

#[macro_export]
macro_rules! ERR_NAME_IN_USE {
    () => {
        "ERR 201 NAME_IN_USE\n"
    };
}

#[macro_export]
macro_rules! ERR_NO_EXIT {
    () => {
        "ERR 301 NO_EXIT\n"
    };
}

#[macro_export]
macro_rules! ERR_BAD_COMMAND {
    () => {
        "ERR 400 BAD_COMMAND\n"
    };
}

#[macro_export]
macro_rules! ERR_NOT_IN_GROUP {
    () => {
        "ERR 401 NOT_IN_GROUP\n"
    };
}

#[macro_export]
macro_rules! ERR_ALREADY_IN_GROUP {
    () => {
        "ERR 402 ALREADY_IN_GROUP\n"
    };
}

#[macro_export]
macro_rules! ERR_INVITE_REQUIRED {
    () => {
        "ERR 403 INVITE_REQUIRED\n"
    };
}

#[macro_export]
macro_rules! ERR_FORBIDDEN {
    () => {
        "ERR 403 FORBIDDEN\n"
    };
}

#[macro_export]
macro_rules! ERR_INSUFFICIENT {
    () => {
        "ERR 403 INSUFFICIENT\n"
    };
}

#[macro_export]
macro_rules! ERR_ITEM_NOT_FOUND {
    () => {
        "ERR 404 ITEM_NOT_FOUND\n"
    };
}

#[macro_export]
macro_rules! ERR_GROUP_NOT_FOUND {
    () => {
        "ERR 404 GROUP_NOT_FOUND\n"
    };
}

#[macro_export]
macro_rules! ERR_PLAYER_NOT_FOUND {
    () => {
        "ERR 404 PLAYER_NOT_FOUND\n"
    };
}

#[macro_export]
macro_rules! ERR_ITEM_NOT_IN_INVENTORY {
    () => {
        "ERR 404 ITEM_NOT_IN_INVENTORY\n"
    };
}

#[macro_export]
macro_rules! ERR_NOT_A_HEALING_ITEM {
    () => {
        "ERR 405 NOT_A_HEALING_ITEM\n"
    };
}

#[macro_export]
macro_rules! ERR_NPC_NOT_FOUND {
    () => {
        "ERR 404 NPC_NOT_FOUND\n"
    };
}

#[macro_export]
macro_rules! ERR_COMMAND_NOT_FOUND {
    () => {
        "ERR 404 COMMAND_NOT_FOUND\n"
    };
}

#[macro_export]
macro_rules! ERR_NPC_NOT_HOSTILE {
    () => {
        "ERR 405 NPC_NOT_HOSTILE\n"
    };
}

#[macro_export]
macro_rules! ERR_NO_QUEST_AVAILABLE {
    () => {
        "ERR 406 NO_QUEST_AVAILABLE\n"
    };
}

#[macro_export]
macro_rules! ERR_TOO_MANY_REQUESTS {
    () => {
        "ERR 429 TOO_MANY_REQUESTS\n"
    };
}

#[macro_export]
macro_rules! ERR_CONNECTION_FAILED {
    () => {
        "ERR 900 CONNECTION_FAILED\n"
    };
}

#[macro_export]
macro_rules! ERR_SEND_FAILED {
    () => {
        "ERR 901 SEND_FAILED\n"
    };
}

#[macro_export]
macro_rules! ERR_TIMEOUT {
    () => {
        "ERR 904 TIMEOUT\n"
    };
}
