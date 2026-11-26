use ahash::{HashMap, HashMapExt};
use clap::Parser;
use ft_tap::server::actors::*;
use ft_tap::server::clis::*;
use ft_tap::server::consts::*;
use ft_tap::server::logger::*;
use ft_tap::server::schemas::*;
use ft_tap::server::world::*;
use ft_tap::*;
use std::env;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::mpsc::unbounded_channel;
use tokio::time::Instant;

#[tokio::main]
async fn main() {
    let config = cli_unwrap!(Cli::parse());
    let log_rx = init_logger(config.log_format);
    tokio::spawn(async move {
        log_actor(log_rx).await;
    });

    let world_file = WorldFile::load(&config);
    let mut refs = NamesRef {
        items: HashMap::new(),
        npcs: HashMap::new(),
        quests: HashMap::new(),
    };
    for (id, item) in &world_file.items {
        let suffix = id.strip_prefix("item.").unwrap_or(id).to_string();
        if item.obtainable {
            refs.items
                .insert(item.name.to_string().to_lowercase(), id.to_string());
            refs.items.insert(suffix, id.to_string());
        } else {
            refs.items.insert(id.to_string(), "".to_string());
            refs.items.insert(suffix, "".to_string());
        }
    }
    for (id, npc) in &world_file.npcs {
        let suffix = id.strip_prefix("npc.").unwrap_or(id).to_string();
        refs.npcs
            .insert(npc.name.to_string().to_lowercase(), id.to_string());
        refs.npcs.insert(suffix, id.to_string());
    }
    for (id, quest) in &world_file.quests {
        refs.quests
            .insert(quest.name.to_string().to_lowercase(), id.to_string());
    }
    let _ = NAMES_REFS.set(refs);
    let _ = WORLD_FILE.set(world_file);

    let addr_str = format!("{}:{}", config.host, config.port);
    match TcpListener::bind(&addr_str).await {
        Ok(listener) => {
            omlog!(
                INFO server
                [Server is listening on ({addr_str}"...")]
            );
            let (g_tx, g_rx) = unbounded_channel::<Request>();
            let (a_tx, a_rx) = unbounded_channel::<Request>();
            let mut txs = Transmitters {
                auth: a_tx,
                global: g_tx,
                rooms: HashMap::new(),
            };

            tokio::spawn(async move {
                global_actor(g_rx).await;
            });
            tokio::spawn(async move {
                auth_actor(a_rx).await;
            });
            for id in WORLD_FILE.get().unwrap().rooms.keys() {
                let (tx, rx) = unbounded_channel::<Request>();
                tokio::spawn(async move {
                    room_actor(rx, id).await;
                });
                txs.rooms.insert(id, tx);
            }
            let _ = TXS.set(txs);
            let mut timer = Instant::now();
            let mut connect_count: HashMap<String, u32> = HashMap::new();
            loop {
                if timer.elapsed().as_secs() >= 5 {
                    connect_count.clear();
                    timer = Instant::now();
                }
                match listener.accept().await {
                    Ok((mut stream, client_addr)) => {
                        let _ = stream.set_nodelay(true);
                        omlog!(INFO connection [New TCP connection established from {client_addr}] { "ip": client_addr.to_string(), "action": "connect" });
                        let client_addr_str = client_addr.ip().to_string();
                        let count = *connect_count.get(&client_addr_str).unwrap_or(&0);
                        if count >= 500 {
                            omlog!(WARN abuse [Potential reconnection spam detected "(connection >= 100/s)"] { "reason": "rapid_connections" });
                            omw!(Txt (stream) <-- OK hello (proto=1));
                            omw!(Err (stream) <-- ERR_TOO_MANY_REQUESTS);
                            omlog!(INFO wire [-> {client_addr} ("OK hello proto=1") (" | ") ("ERR 429 TOO_MANY_REQUESTS")] { "ip": client_addr.to_string(), "line": "OK hello proto=1 | ERR 429 TOO_MANY_REQUESTS" });
                            continue;
                        }
                        connect_count.insert(client_addr_str, count + 1);
                        tokio::spawn(async move {
                            player_actor(stream, client_addr).await;
                        });
                    }
                    Err(error) => {
                        omlog!(ERROR error [Connection accept failed: {error}]);
                    }
                }
            }
        }
        Err(error) => {
            let host = &config.host;
            let host_from = &config.host_from;
            let port = &config.port;
            let port_from = &config.port_from;
            omlog_sync!(
                ERROR error
                [Listening failed ("(host='" {host} "'" {host_from} ", port='" {port} "'" {port_from} "):") {error}]
            );
            std::process::exit(1);
        }
    }
}
