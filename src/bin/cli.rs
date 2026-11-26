use ft_tap::cli::main::{format_line, show_help};
use rustyline_async::{Readline, ReadlineEvent};
use std::env;
use std::io::Write;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

#[tokio::main]
async fn main() {
    let host = env::var("TAP_HOST").unwrap_or_else(|_| "127.0.0.2".to_owned());
    let port = env::var("TAP_PORT").unwrap_or_else(|_| "4242".to_owned());
    let address = format!("{host}:{port}");

    match TcpStream::connect(&address).await {
        Ok(stream) => {
            let (mut rl, mut stdout) = Readline::new("> ".to_owned()).unwrap();

            let (read_half, mut write_half) = stream.into_split();
            let mut server_reader = BufReader::new(read_half);

            let mut server_line = String::new();
            let mut disconnect_message: Option<String> = None;

            if server_reader.read_line(&mut server_line).await.unwrap_or(0) == 0 {
                drop(rl);
                println!("\nConnection closed by server.");
                return;
            }
            let _ = writeln!(stdout, "server: {}", server_line.trim_end());
            server_line.clear();
            let mut authenticated = false;
            let _ = writeln!(stdout, "Connected to server!");
            let _ = writeln!(stdout, "Enter your Player Name: ");

            while !authenticated {
                tokio::select! {
                    cmd = rl.readline() => match cmd {
                        Ok(ReadlineEvent::Line(name)) => {
                            let name = name.trim();
                            if name.is_empty() { continue; }
                            rl.add_history_entry(name.to_string());

                            let connect_cmd = format!("CONNECT {}\n", name);
                            if write_half.write_all(connect_cmd.as_bytes()).await.is_err() {
                                disconnect_message = Some("\nError sending CONNECT command.".to_string());
                                break;
                            }
                        }
                        Ok(ReadlineEvent::Eof) | Ok(ReadlineEvent::Interrupted) => {
                            disconnect_message = Some("Exiting...".to_string());
                            break;
                        }
                        Err(_) => { break; }
                    },
                    result = server_reader.read_line(&mut server_line) => match result {
                        Ok(0) => {
                            disconnect_message = Some("\nConnection closed by server (Timeout).".to_string());
                            break;
                        }
                        Ok(_) => {
                            if server_line.starts_with("OK connected") {
                                authenticated = true;
                                let _ = writeln!(stdout, "Server {}", server_line.trim_end());
                            } else {
                                let _ = writeln!(stdout, "Server {}", server_line.trim_end());
                            }
                            server_line.clear();
                        }
                        Err(e) => {
                            disconnect_message = Some(format!("Error reading from server: {}", e));
                            break;
                        }
                    }
                }
            }

            if disconnect_message.is_some() || !authenticated {
                drop(rl);
                if let Some(msg) = disconnect_message {
                    println!("{}", msg);
                }
                return;
            }

            let mut last_command: Option<String> = None;
            loop {
                tokio::select! {
                    cmd = rl.readline() => match cmd {
                        Ok(ReadlineEvent::Line(line)) => {
                            let input = line.trim();
                            if input.is_empty() { continue; }
                            rl.add_history_entry(input.to_string());

                            if input.to_uppercase() == "HELP" {
                                let help_text = show_help();
                                let _ = writeln!(stdout, "{}", help_text);
                                continue;
                            }

                            last_command = Some(input.to_uppercase());

                            let cmd_to_send = format!("{}\n", input);
                            if write_half.write_all(cmd_to_send.as_bytes()).await.is_err() {
                                disconnect_message = Some("Error sending command to server.".to_string());
                                break;
                            }
                            if input.to_uppercase() == "QUIT" {
                                break;
                            }
                        }
                        Ok(ReadlineEvent::Eof) | Ok(ReadlineEvent::Interrupted) => {
                            disconnect_message = Some("Exiting...".to_string());
                            break;
                        }
                        Err(_) => { break; }
                    },
                    result = server_reader.read_line(&mut server_line) => match result {
                        Ok(0) => {
                            disconnect_message = Some("\nConnection closed by server.".to_string());
                            break;
                        }
                        Ok(_) => {
                            let msg_format = format_line(&server_line, last_command.as_deref());
                            if msg_format.is_empty() {
                                let _ = writeln!(stdout, "{}", server_line.trim_end());
                            } else {
                                let _ = writeln!(stdout, "{}", msg_format);
                            }
                            server_line.clear();
                        }
                        Err(error) => {
                            disconnect_message = Some(format!("Error reading from server: {}", error));
                            break;
                        }
                    }
                }
            }

            drop(rl);
            if let Some(msg) = disconnect_message {
                println!("{}", msg);
            }
        }
        Err(e) => {
            eprintln!("Error connecting to server {} ", e);
        }
    }
}
