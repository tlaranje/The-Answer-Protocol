use crate::utils::Storage;
use ahash::{HashMap, HashMapExt};
use std::sync::Arc;
use std::{cmp::Ordering, collections::VecDeque};
use tokio::{
    io::{self, AsyncBufRead, AsyncBufReadExt, AsyncReadExt, BufReader},
    net::tcp::{OwnedReadHalf, OwnedWriteHalf},
    sync::{Mutex, mpsc::UnboundedSender},
};
pub struct Player {
    pub room_id: &'static str,
    pub hp: i64,
    pub inventory: Storage,
    pub souls: Storage,
    pub quests: HashMap<&'static str, bool>,
    pub dialog_instances: HashMap<&'static str, usize>,
}

pub enum Request {
    Connect(UnboundedSender<Response>, String),
    Disconnect(String, Option<Box<Player>>),
    ListPlayers(UnboundedSender<Response>),
    Chat(String, String),
    GroupInvite(UnboundedSender<Response>, String, String, Group),
    Look(UnboundedSender<Response>),
    Take(UnboundedSender<Response>, String, String),
    Drop(String, &'static str),
    Talk(UnboundedSender<Response>, String),
    Quest(UnboundedSender<Response>, String),
    ActivateQuest(UnboundedSender<Response>, String, String),
    Attack(UnboundedSender<Response>, String, i64, bool, String),
    Defend(String),
    Flee(String),
    Heal(String),
    DeathPlayer(String, &'static str),
}

pub enum Response {
    Connected(Box<Player>),
    GroupInvite(UnboundedSender<Response>, String, Group),
    GroupKicked(String),
    Attack(&'static str, i64, i64, i64),
    Take(&'static str),
    Talk(&'static str, &'static Vec<String>),
    Quest(&'static Vec<String>),
    ActivateQuest(String),
    Evt(Arc<String>),
    Ok(Arc<String>),
    Err(&'static str),
}

pub struct NamesRef {
    pub items: HashMap<String, String>,
    pub npcs: HashMap<String, String>,
    pub quests: HashMap<String, String>,
}

pub struct Transmitters {
    pub auth: UnboundedSender<Request>,
    pub global: UnboundedSender<Request>,
    pub rooms: HashMap<&'static str, UnboundedSender<Request>>,
}

#[derive(Eq, PartialEq)]
pub struct RespawnInstance<'a> {
    pub id: &'a str,
    pub at: u128,
}

impl<'a> Ord for RespawnInstance<'a> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.at.cmp(&self.at).then_with(|| self.id.cmp(other.id))
    }
}

impl<'a> PartialOrd for RespawnInstance<'a> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct GroupInner {
    members: HashMap<String, UnboundedSender<Response>>,
    leader: String,
}

#[derive(Clone)]
pub struct Group {
    inner: Arc<Mutex<GroupInner>>,
}

impl Group {
    pub fn new(leader: &str, tx: &UnboundedSender<Response>) -> Self {
        let mut members = HashMap::new();
        members.insert(leader.to_string(), tx.clone());
        Self {
            inner: Arc::new(Mutex::new(GroupInner {
                members,
                leader: leader.to_string(),
            })),
        }
    }

    pub async fn join(&self, username: &str, tx: &UnboundedSender<Response>) -> Option<()> {
        let mut lock = self.inner.lock().await;
        if lock.leader.is_empty() {
            return None;
        }
        crate::respond!(Evt [lock.members] <-- GROUP JOIN {username});
        lock.members.insert(username.to_string(), tx.clone());
        Some(())
    }

    pub async fn members(&self) -> Vec<String> {
        self.inner.lock().await.members.keys().cloned().collect()
    }

    pub async fn leave(&self, username: &str) {
        let mut lock = self.inner.lock().await;
        lock.members.remove(username);
        crate::respond!(Evt [lock.members] <-- GROUP LEAVE {username});
        if username == lock.leader {
            lock.leader.clear();
        }
    }

    pub async fn kick(&self, username: &str) -> bool {
        let mut lock = self.inner.lock().await;
        if username == lock.leader {
            return false;
        }

        let Some(tx) = lock.members.remove(username) else {
            return false;
        };
        let _ = tx.send(Response::GroupKicked(username.to_string()));
        crate::respond!(Evt [lock.members] <-- GROUP LEAVE {username});
        true
    }

    pub async fn chat(&self, username: &str, msg: &str) -> Option<()> {
        let lock = self.inner.lock().await;
        if lock.leader.is_empty() {
            return None;
        }
        let username = username.to_string();
        crate::respond!(Evt [lock.members] ~ username <-- GROUP CHAT {username} {msg});
        Some(())
    }
}

#[macro_export]
macro_rules! request {
    ($tp:ident ($tx:expr) <-- $($data:tt)+) => {
        let _ = $tx.send(Request::$tp($($data)+));
    };
}

#[macro_export]
macro_rules! respond {
    (Ok [$map:expr] <-- $($data:tt)+) => {
        let cache = Arc::new($crate::f!($($data)+));
        for (_, _tx) in &$map {
            let _ = _tx.send(Response::Ok(cache.clone()));
        }
    };
    (Ok ($tx:expr) <-- $($data:tt)+) => {
        let _ = $tx.send(Response::Ok(Arc::new($crate::f!($($data)+))));
    };
    (Evt [$map:expr] <-- $($data:tt)+) => {
        let cache = Arc::new($crate::f!(EVT $($data)+));
        for (_, _tx) in &$map {
            let _ = _tx.send(Response::Evt(cache.clone()));
        }
    };
    (Evt [$map:expr] ~ $skip:ident <-- $($data:tt)+) => {
        let cache = Arc::new($crate::f!(EVT $($data)+));
        let __skip: &String = &$skip;
        for (_k, _tx) in &$map {
            if _k != __skip {
                let _ = _tx.send(Response::Evt(cache.clone()));
            }
        }
    };
    (Evt ($tx:expr) <-- $($data:tt)+) => {
        let _ = $tx.send(Response::Evt(Arc::new($crate::f!(EVT $($data)+))));
    };
    (Err ($tx:expr) <-- $($data:tt)+) => {
        let _ = $tx.send(Response::Err(($($data)+!())));
    };
    ($tp:ident ($tx:expr) <-- $($data:tt)+) => {
        let _ = $tx.send(Response::$tp($($data)+));
    };
    ($tp:ident [$map:expr] <-- $($data:tt)+) => {
        let cache = ($($data)+);
        for (_, _tx) in &$map {
            let _ = _tx.send(Response::$tp(cache.clone()));
        }
    };
}

#[macro_export]
macro_rules! omw { //Oh My Write
    (Err ($stream:expr) <-- $err:ident) => {
        let _ = $stream.write_all(($err!()).as_bytes()).await;
    };
    (Data ($stream:expr) <-- $($data:tt)+) => {
        let _ = $stream.write_all(f!(({($($data)+)}"\n")).as_bytes()).await;
    };
    (Raw ($stream:expr) <-- $($data:tt)+) => {
        let _ = $stream.write_all(($($data)+).as_bytes()).await;
    };
    (Txt ($stream:expr) <-- $($data:tt)+) => {
        let _ = $stream.write_all(f!((($($data)+)"\n")).as_bytes()).await;
    };
    (Err [$lock:expr] ($stream:expr) <-- $err:ident) => {
        $lock = false;
        let _ = $stream.write_all(($err!()).as_bytes()).await;
    };
    (Data [$lock:expr] ($stream:expr) <-- $($data:tt)+) => {
        $lock = false;
        let _ = $stream.write_all(f!(({($($data)+)}"\n")).as_bytes()).await;
    };
    (Raw [$lock:expr] ($stream:expr) <-- $($data:tt)+) => {
        $lock = false;
        let _ = $stream.write_all(($($data)+).as_bytes()).await;
    };
    (Txt [$lock:expr] ($stream:expr) <-- $($data:tt)+) => {
        $lock = false;
        let _ = $stream.write_all(f!((($($data)+)"\n")).as_bytes()).await;
    };
}

pub async fn read_line_bytes<R>(reader: &mut R, line_buffer: &mut Vec<u8>) -> io::Result<usize>
where
    R: AsyncBufRead + Unpin,
{
    line_buffer.clear();
    let mut total = 0usize;
    loop {
        let n = (&mut *reader)
            .take(1025)
            .read_until(b'\n', line_buffer)
            .await?;
        if n == 0 {
            break;
        }
        total += n;
        if line_buffer.ends_with(b"\n") {
            break;
        }
        if line_buffer.len() > 1024 {
            line_buffer.clear();
        }
    }
    Ok(total)
}

pub type OMCExportData = (
    BufReader<OwnedReadHalf>,
    crate::logger::WireLogger<OwnedWriteHalf>,
    Vec<u8>,
    VecDeque<(String, String)>,
);

#[macro_export]
macro_rules! oh_my_client_init {
    ($stream:ident, $writer:ident, $buf_reader:ident, $buffer:ident, $queue:ident, EXPORT $export_data:ident, $peer:expr) => {
        let (reader, $writer) = $stream.into_split();
        let mut $export_data: OMCExportData = (
            BufReader::new(reader),
            $crate::logger::WireLogger::new($writer, ($peer).to_string()),
            Vec::new(),
            VecDeque::new(),
        );
        let mut $buf_reader = &mut $export_data.0;
        let $writer = &mut $export_data.1;
        let mut $buffer = &mut $export_data.2;
        let $queue = &mut $export_data.3;
    };
    ($stream:ident, $writer:ident, $buf_reader:ident, $buffer:ident, $queue:ident, ) => {
        let (reader, mut $writer) = $stream.into_split();
        let mut $buf_reader = BufReader::new(reader);
        let mut $buffer = Vec::new();
        let mut $queue: VecDeque<(String, String)> = VecDeque::new();
    };
    ($stream:ident, $writer:ident, $buf_reader:ident, $buffer:ident, $queue:ident, IMPORT $import_data:expr) => {
        let mut $buf_reader = $import_data.0;
        let mut $writer = $import_data.1;
        let mut $buffer = $import_data.2;
        let mut $queue = $import_data.3;
    };
}

#[macro_export]
macro_rules! oh_my_client {
    (
    $([EXPORTABLE $export_data:ident $(, $export_addr:expr)?])?
    $([IMPORT $import_data:expr])?
    $stream:ident --> {
        LOCK $lock:ident
        WRITER $writer:ident
        $(BEFORE_CMD $before:block)?
        READ_CMD($req_data:ident) { $($req_cmd:literal => $req_block:block )* }
        $(QUIT $quit:block)?
        ERR($error:ident) $err:block
        $(FINALLY $finally:block)?
    }
    $rx:tt --> { $($resp_id:ident$(($($resp_exp:tt)+))? => $resp_block:block )* }
    $(TIMEOUT $timeout_secs:tt $timeout:block)?) => {
        oh_my_client_init!($stream, $writer, buf_reader, buffer, queue, $(EXPORT $export_data $(, $export_addr)?)? $(IMPORT $import_data)?);
        let mut $lock = false;
        let mut timer = Instant::now();
        loop {
            if $lock && timer.elapsed().as_secs() >= 5 {
                $crate::omlog!(WARN abuse [Command execution timed out after 5 seconds] { "reason": "command_timeout" });
                omw!(Err ($writer) <-- ERR_TIMEOUT);
                $lock = false;
                timer = Instant::now();
            }
            if !$lock {
                if let Some((cmd, data)) = queue.pop_front() {
                    $lock = true;
                    timer = Instant::now();
                    let $req_data = data.as_str();
                    $($before)?
                    match cmd.as_str() {
                        $($req_cmd => {$req_block})*
                        "QUIT" => {
                            $crate::omlog!(INFO command [Client executed QUIT] { "command": "QUIT" });
                            omw!(Txt ($writer) <-- OK bye);
                            $($quit)?
                            $($finally)?
                        }
                        _ => {
                            $crate::omlog!(WARN abuse [Unknown command received: ("'"{cmd}"'")] { "command": cmd, "reason": "unknown_command" });
                            omw!(Err [$lock] ($writer) <-- ERR_COMMAND_NOT_FOUND);
                        }
                    }
                    if !$lock && !queue.is_empty() { continue; }
                }
            }
            tokio::select! {
                result = read_line_bytes(&mut buf_reader, &mut buffer) => {
                    match result {
                        Ok(0) => {
                            $($quit)?
                            $($finally)?
                        }
                        Ok(total_bytes) => {
                            if queue.len() >= 100 {
                                $crate::omlog!(WARN abuse [Potential command flooding detected "(queue full >= 100)"] { "reason": "command_flooding" });
                                omw!(Err ($writer) <-- ERR_TOO_MANY_REQUESTS);
                                continue;
                            }
                            if total_bytes > 1024 {
                                $crate::omlog!(WARN abuse [Message exceeded max length "(" {total_bytes} "bytes > 1024)"] { "reason": "oversized_message", "bytes": total_bytes });
                                omw!(Err ($writer) <-- ERR_BAD_COMMAND);
                                continue;
                            }
                            let Ok(mut line) = String::from_utf8(buffer.clone()) else {
                                $crate::omlog!(WARN abuse ["Non UTF-8 command received"] { "reason": "invalid_utf8" });
                                omw!(Err ($writer) <-- ERR_BAD_COMMAND);
                                continue;
                            };
                            line.retain(|c| !c.is_control());
                            split_once!(cmd, data = &line.trim());
                            let cmd = cmd.to_uppercase();
                            queue.push_back((cmd, data.to_string()));
                        }
                        Err($error) => {
                            $err
                            $($finally)?
                        }
                    }
                }
                Some(response) = $rx.recv() => {
                    match response {
                        $(Response::$resp_id$(($($resp_exp)+))? => {$resp_block})*
                        _ => continue
                    };
                }
                 $(
                _ = ::tokio::time::sleep(::std::time::Duration::from_secs($timeout_secs)) => {
                    $timeout
                }
                )?
            }
        }
    };
}

#[macro_export]
macro_rules! try_get_let {
    () => {};
    (mut $id:ident = $map:ident[$key:expr] $(!{$($or:tt)*})? $(; $($rest:tt)*)?) => {
        let Some($id) = $map.get_mut($key) else {
            $($($or)*)?
            continue;
        };
        $($crate::try_get_let!($($rest)*);)?
    };
    ($id:ident = $map:ident[$key:expr] $(!{$($or:tt)*})? $(; $($rest:tt)*)?) => {
        let Some($id) = $map.get($key) else {
            $($($or)*)?
            continue;
        };
        $($crate::try_get_let!($($rest)*);)?
    };
}

#[macro_export]
macro_rules! unref_name_instance {
    ($id:ident = ($refs:expr)[$data:expr] => $starts_with:literal ? [$lock:ident] $writer:ident <-- $err:ident) => {
        let $id = {
            let id = $data.to_lowercase();
            match $refs.get(&id) {
                Some(id) => id.to_string(),
                None => id,
            }
        };
        if !$id.starts_with($starts_with) {
            omw!(Err [$lock] ($writer) <-- $err);
            continue;
        }
    };
}

#[macro_export]
macro_rules! spawn_instance {
    (($instances:expr, $items_def:expr => $items_spawned:expr, $npcs_def:expr => $npcs_stats:expr) += $new_instance_id:ident($id:expr)) => {
        let _id = $new_instance_id($id);
        if $id.starts_with("npc.") {
            let hp = $npcs_def.get($id).unwrap().stats.hp;
            $npcs_stats.insert(_id.clone(), hp);
        } else if let Some(ms) = $items_def.get($id).unwrap().respawn_delay_ms {
            $items_spawned.insert(_id.clone(), ms);
        }
        $instances
            .entry($id)
            .or_insert(VecDeque::new())
            .push_back(_id);
    };
}

#[macro_export]
macro_rules! oh_my_instances {
    ($var:ident = ($map:expr)[$key:expr] ? $tx:ident <-- $err:ident) => {
        let $var = {
            match ($map).get_key_value(&*$key) {
                Some((key, arr)) => {
                    if arr.is_empty() {
                        respond!(Err ($tx) <-- $err);
                        continue;
                    }
                    *key
                }
                None => {
                    respond!(Err ($tx) <-- $err);
                    continue;
                }
            }
        };
    };
}
