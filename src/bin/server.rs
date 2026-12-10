use clap::Parser;
use ft_tap::server::{Game, client, log};
use std::io::Result;
use std::net::{TcpListener, IpAddr};
use std::process::exit;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Parser)]
pub struct Cli {
    #[arg(long)]
    pub ip: IpAddr,
    #[arg(long)]
    pub port: u16,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let game = Arc::new(Mutex::new(Game::new()));
    let listener = if let Ok(listener) = TcpListener::bind(format!("{}:{}", cli.ip, cli.port)) {
        log(
            format!("Server is listening on {}:{}", cli.ip, cli.port),
            "INFO", "SERVER"
        );
        listener
    } else {
        log(
            format!("Failed to bind to address {}:{}", cli.ip, cli.port),
            "ERROR", "SERVER"
        );
        exit(1);
    };

    for (id, stream) in (0u64..).zip(listener.incoming()) {
        let Ok(stream) = stream else { continue };
        let game = Arc::clone(&game);
        thread::spawn(move || client(stream, id, game));
    }
    Ok(())
}
