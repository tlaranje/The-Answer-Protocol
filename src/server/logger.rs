use chrono::{DateTime, Local};
use owo_colors::OwoColorize;
use serde_json::{Map, Value, json};
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;
use std::{fmt, sync::LazyLock};
use tokio::io::AsyncWrite;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

pub struct WireLogger<W> {
    inner: W,
    username: String,
    ip: String,
    pending: Vec<u8>,
}

impl<W: AsyncWrite + Unpin> WireLogger<W> {
    pub fn new(inner: W, ip: String) -> Self {
        Self {
            inner,
            username: String::new(),
            ip,
            pending: Vec::new(),
        }
    }

    pub fn set_username(&mut self, username: String) {
        self.username = username;
    }

    pub async fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        use tokio::io::AsyncWriteExt;
        self.inner.write_all(bytes).await?;
        self.pending.extend_from_slice(bytes);
        while let Some(pos) = self.pending.iter().position(|b| *b == b'\n') {
            let mut line = self.pending.drain(..=pos).collect::<Vec<u8>>();
            line.pop();
            let line = String::from_utf8_lossy(&line);
            log_record(
                LogLevel::Info,
                "wire",
                &format!("-> {} {}", self.ip, line),
                Some(json!({
                    "player": self.username,
                    "ip": self.ip,
                    "line": line,
                })),
                false,
            );
        }
        Ok(())
    }
}

pub static LOG_FORMAT: OnceLock<LogFormat> = OnceLock::new();
pub static LOG_SENDER: OnceLock<UnboundedSender<LogMessage>> = OnceLock::new();
pub static LOG_RESOLVE: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(false));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

impl LogFormat {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "json" => LogFormat::Json,
            _ => LogFormat::Text,
        }
    }
}

impl fmt::Display for LogFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogFormat::Text => write!(f, "text"),
            LogFormat::Json => write!(f, "json"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

pub struct LogMessage {
    pub timestamp: DateTime<Local>,
    pub level: LogLevel,
    pub category: String,
    pub message: String,
    pub fields: Option<Value>,
    pub resolve: bool,
}

pub fn init_logger(format: LogFormat) -> UnboundedReceiver<LogMessage> {
    let _ = LOG_FORMAT.set(format);
    let (tx, rx) = mpsc::unbounded_channel::<LogMessage>();
    let _ = LOG_SENDER.set(tx);
    rx
}

pub fn current_log_format() -> LogFormat {
    *LOG_FORMAT.get().unwrap_or(&LogFormat::Text)
}

pub async fn log_actor(mut rx: UnboundedReceiver<LogMessage>) {
    while let Some(msg) = rx.recv().await {
        emit_log(
            msg.timestamp,
            msg.level,
            &msg.category,
            &msg.message,
            msg.fields,
            msg.resolve,
        );
    }
}

pub fn log_record(
    level: LogLevel,
    category: &str,
    message: &str,
    fields: Option<Value>,
    resolve: bool,
) {
    let now = Local::now();
    if let Some(sender) = LOG_SENDER.get() {
        let _ = sender.send(LogMessage {
            timestamp: now,
            level,
            category: category.to_string(),
            message: message.to_string(),
            fields,
            resolve,
        });
    } else {
        emit_log(now, level, category, message, fields, resolve);
    }
}

fn emit_log(
    now: DateTime<Local>,
    level: LogLevel,
    category: &str,
    message: &str,
    fields: Option<Value>,
    resolve: bool,
) {
    let format = current_log_format();

    match format {
        LogFormat::Json => {
            let mut map = Map::new();
            map.insert("timestamp".to_string(), json!(now.to_rfc3339()));
            map.insert("level".to_string(), json!(level.as_str()));
            map.insert("category".to_string(), json!(category));
            map.insert("message".to_string(), json!(message));

            if let Some(Value::Object(extra)) = fields {
                for (k, v) in extra {
                    map.insert(k, v);
                }
            }

            let line = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
            if level == LogLevel::Error {
                eprintln!("{}", line);
            } else {
                println!("{}", line);
            }
        }
        LogFormat::Text => {
            let time_str = now.format("%Y-%m-%d %H:%M:%S%.3f").to_string();
            let level_str = match level {
                LogLevel::Debug => "DEBUG".bold().magenta().to_string(),
                LogLevel::Info => "INFO".bold().blue().to_string(),
                LogLevel::Warn => "WARN".bold().yellow().to_string(),
                LogLevel::Error => "ERROR".bold().red().to_string(),
            };
            let cat_str = format!("[{}]", category.to_uppercase())
                .bold()
                .cyan()
                .to_string();

            let mut fields_str = String::new();
            if let Some(Value::Object(extra)) = fields {
                let mut parts = Vec::new();
                for (k, v) in extra {
                    let val_str = match v {
                        Value::String(s) => s,
                        _ => v.to_string(),
                    };
                    parts.push(format!("{}={}", k.dimmed(), val_str));
                }
                if !parts.is_empty() {
                    fields_str = format!(" {}", parts.join(" ").dimmed());
                }
            }

            if level == LogLevel::Error {
                eprintln!(
                    "{} {} {} {}{}",
                    format!("[{}]", time_str).dimmed(),
                    level_str,
                    cat_str,
                    message.red(),
                    fields_str
                );
            } else {
                println!(
                    "{} {} {} {}{}",
                    format!("[{}]", time_str).dimmed(),
                    level_str,
                    cat_str,
                    message,
                    fields_str
                );
            }
        }
    }
    if resolve {
        LOG_RESOLVE.store(true, std::sync::atomic::Ordering::Release);
    }
}

#[macro_export]
macro_rules! log_level_enum {
    (INFO) => {
        $crate::logger::LogLevel::Info
    };
    (Info) => {
        $crate::logger::LogLevel::Info
    };
    (info) => {
        $crate::logger::LogLevel::Info
    };
    (WARN) => {
        $crate::logger::LogLevel::Warn
    };
    (Warn) => {
        $crate::logger::LogLevel::Warn
    };
    (warn) => {
        $crate::logger::LogLevel::Warn
    };
    (ERROR) => {
        $crate::logger::LogLevel::Error
    };
    (Error) => {
        $crate::logger::LogLevel::Error
    };
    (error) => {
        $crate::logger::LogLevel::Error
    };
    (DEBUG) => {
        $crate::logger::LogLevel::Debug
    };
    (Debug) => {
        $crate::logger::LogLevel::Debug
    };
    (debug) => {
        $crate::logger::LogLevel::Debug
    };
}

#[macro_export]
macro_rules! omlog {
    ($level:ident $cat:ident [$($msg:tt)*] { $($fields:tt)* }) => {
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            stringify!($cat),
            &$crate::f!($($msg)*),
            Some(::serde_json::json!({ $($fields)* })),
            false
        )
    };
    ($level:ident $cat:ident [$($msg:tt)*]) => {
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            stringify!($cat),
            &$crate::f!($($msg)*),
            None,
            false
        )
    };
    ($level:ident [$($msg:tt)*] { $($fields:tt)* }) => {
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            "server",
            &$crate::f!($($msg)*),
            Some(::serde_json::json!({ $($fields)* })),
            false
        )
    };
    ($level:ident [$($msg:tt)*]) => {
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            "server",
            &$crate::f!($($msg)*),
            None,
            false
        )
    };
}

#[macro_export]
macro_rules! omlog_sync {
    ($level:ident $cat:ident [$($msg:tt)*] { $($fields:tt)* }) => {
        LOG_RESOLVE.store(false, std::sync::atomic::Ordering::Release);
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            stringify!($cat),
            &$crate::f!($($msg)*),
            Some(::serde_json::json!({ $($fields)* })),
            true
        );
        while !LOG_RESOLVE.load(std::sync::atomic::Ordering::Acquire) {}
    };
    ($level:ident $cat:ident [$($msg:tt)*]) => {
        LOG_RESOLVE.store(false, std::sync::atomic::Ordering::Release);
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            stringify!($cat),
            &$crate::f!($($msg)*),
            None,
            true
        );
        while !LOG_RESOLVE.load(std::sync::atomic::Ordering::Acquire) {}
    };
    ($level:ident [$($msg:tt)*] { $($fields:tt)* }) => {
        LOG_RESOLVE.store(false, std::sync::atomic::Ordering::Release);
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            "server",
            &$crate::f!($($msg)*),
            Some(::serde_json::json!({ $($fields)* })),
            true
        );
        while !LOG_RESOLVE.load(std::sync::atomic::Ordering::Acquire) {}

    };
    ($level:ident [$($msg:tt)*]) => {
        LOG_RESOLVE.store(false, std::sync::atomic::Ordering::Release);
        $crate::logger::log_record(
            $crate::log_level_enum!($level),
            "server",
            &$crate::f!($($msg)*),
            None,
            true
        );
        while !LOG_RESOLVE.load(std::sync::atomic::Ordering::Acquire) {}
    };
}
