use std::io::{BufRead, BufReader, BufWriter, Error, Result};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use super::{Game, send, log};

pub fn client(stream: TcpStream, id: u64, game: Arc<Mutex<Game>>) -> Result<()> {
    let mut reader = BufReader::new(stream);
    let mut authenticated = false;
    let mut line = String::new();

    let mut writer = BufWriter::new(reader.get_ref().try_clone()?);
    let result: Result<()> = (|| {
        send("OK hello proto=1".into(), "INFO", "WIRE", &mut writer)?;

        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }   

            let command = line.trim();
            log(format!("{command}"), "INFO", "COMMAND");

            if !command_exists(command) {
                handle_command_syntax_error(command, 202, &mut writer);
                continue;
            }

            let syntax_error = verify_command_syntax(command, &game);
            if syntax_error != 0 {
                handle_command_syntax_error(command, syntax_error, &mut writer);
                continue;
            }

            if command.eq_ignore_ascii_case("QUIT") {
                break;
            }

            if !authenticated {
                let name = command.strip_prefix("CONNECT ").map(str::trim).unwrap();

                let mut game_state = game.lock().map_err(|_| Error::other("game mutex poisoned"))?;

                game_state.players.push(super::game::Player {
                    player_id: id.to_string(),
                    name: name.to_string(),
                });
                drop(game_state);

                authenticated = true;
                send(format!("OK connected {name}"), "INFO", "CONNECTION", &mut writer)?;
            }
        }

        Ok(())
    })();

    if authenticated {
        send("OK bye".into(), "INFO", "CONNECTION", &mut writer)?;
        game.lock()
            .map_err(|_| Error::other("game mutex poisoned"))?.players
            .retain(|player| player.player_id != id.to_string());
    }

    result
}

fn command_exists(command: &str) -> bool {
    let name = command.split_whitespace().next().unwrap_or_default();
    name == "CONNECT" || name.eq_ignore_ascii_case("QUIT")
}

fn verify_command_syntax(command: &str, game: &Arc<Mutex<Game>>) -> i32 {
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let args = args.trim();

    let game_state = match game.lock() { Ok(game_state) => game_state, Err(_) => return 0 };
    let players = game_state.players.iter().any(|player| player.name.as_str() == args);

    match name {
        "CONNECT" if args.is_empty() => 202,
        "CONNECT" if players => 201,
        "LOOK" if !args.is_empty() => 202,
        "QUIT" if !args.is_empty() => 202,
        "MOVE" if !args.is_empty() => 202,
        _ => 0,
    }
}

fn handle_command_syntax_error(_command: &str, error_code: i32, writer: &mut BufWriter<TcpStream>) {
    let error_message = match error_code {
        201 => "NAME_IN_USE",
        202 => "INVALID_COMMAND",
        _ => "UNKNOWN_ERROR",
    };

    send(format!("ERR {error_code} {error_message}"), "ERROR", "COMMAND", writer).unwrap();
}