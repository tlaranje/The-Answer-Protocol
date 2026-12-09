use std::fmt::format;
use std::net::{IpAddr, TcpListener, TcpStream};
use std::io::{Write, Result, BufRead, BufReader};
use std::sync::{Arc, Mutex};
use std::process::{exit};
use clap::Parser;
use std::thread;
use colored::Colorize;
use chrono::Local;

#[derive(Parser)]
struct Cli {
    #[arg(long)]
    ip: IpAddr,
    #[arg(long)]
    port: u16,
}

struct Player {
    player_id: String,
    name: String,
}

struct Room {
    name: String,
}

struct Game {
    players: Vec<Player>,
    rooms: Vec<Room>,
}

impl Game {
    fn new() -> Self {
        Self {
            players: Vec::new(),
            rooms: Vec::new(),
        }
    }
}

fn log(msg: String, log_type: &str, event_type: &str) {
    let start = "❯".bright_black().bold();
    let time_sep = "∶".bright_black().bold();
    let dot = "•".bright_black().bold();
    let arrow = "▸".bright_black().bold();

    let log_type = match log_type {
        "WARN" => log_type.yellow().bold(),
        "ERROR" => log_type.red().bold(),
        _ => log_type.green().bold(),
    };

    let event_type = match event_type {
        "DEBUG" => event_type.purple().bold(),
        _ => event_type.cyan().bold(),
    };

    let now = Local::now().format("%H:%M:%S").to_string().bright_black().bold();

    println!("{start} {now} {time_sep} {log_type} {dot} {event_type} {arrow} {msg}");
}

fn send(reader: &mut BufReader<TcpStream>, id: u64, msg: &str) -> Result<()> {
    //log(id, "->", msg, "INFO");
    writeln!(reader.get_mut(), "{msg}")
}

fn client(stream: TcpStream, id: u64, game: Arc<Mutex<Game>>) -> Result<()> {
    let mut reader = BufReader::new(stream);
    let mut authenticated = false;
    let mut line = String::new();

    let result: Result<()> = (|| {
        writeln!(reader.get_mut(), "OK hello proto=1")?;
        log(format!("OK hello proto=1"), "INFO", "WIRE");

        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }

            let command = line.trim();

            if command.eq_ignore_ascii_case("QUIT") {
                break;
            }

            if !authenticated {
                let Some(name) = command.strip_prefix("CONNECT ").map(str::trim) else {
                    writeln!(reader.get_mut(), "ERR expected CONNECT <name>")?;
                    continue;
                };

                if name.is_empty() {
                    writeln!(reader.get_mut(), "ERR name cannot be empty")?;
                    continue;
                }

                game.lock()
                    .map_err(|_| std::io::Error::other("game mutex poisoned"))?
                    .players
                    .push(Player {
                        player_id: id.to_string(),
                        name: name.to_string(),
                    });

                authenticated = true;
                log(format!("Client {} successfully authenticated as '{}'", id, name), "INFO", "CONNECTION");
                writeln!(reader.get_mut(), "OK connected {name}")?;
            } else {
                writeln!(reader.get_mut(), "ERR command not implemented")?;
            }
        }

        Ok(())
    })();

    if authenticated {
        writeln!(reader.get_mut(), "OK authenticated")?;
        game.lock()
            .map_err(|_| std::io::Error::other("game mutex poisoned"))?
            .players
            .retain(|player| player.player_id != id.to_string());
    }

    result
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let game = Arc::new(Mutex::new(Game::new()));
    let listener = if let Ok(listener) = TcpListener::bind(format!("{}:{}", cli.ip, cli.port)) {
        log(format!("Server is listening on {}:{}", cli.ip, cli.port), "INFO", "SERVER");
        listener
    } else {
        log(format!("Failed to bind to address {}", format!("{}:{}", cli.ip, cli.port)), "ERROR", "SERVER");
        exit(1);
    };

    for (id, stream) in (0u64..).zip(listener.incoming()) {
        let Ok(stream) = stream else { continue };
        let game = Arc::clone(&game);
        thread::spawn(move || client(stream, id, game));
    }
    Ok(())
}