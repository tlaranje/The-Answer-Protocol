use chrono::Local;
use colored::Colorize;
use std::io::{BufWriter, Result, Write};
use std::net::TcpStream;

pub fn send(
    msg: String, log_type: &str, event_type: &str,
    writer: &mut BufWriter<TcpStream>
) -> Result<()> {
    log(msg.clone(), log_type, event_type);
    writeln!(writer, "{msg}")?;
    writer.flush()?;
    Ok(())
}

pub fn log(msg: String, log_type: &str, event_type: &str) {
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

    let now = Local::now()
        .format("%H:%M:%S")
        .to_string()
        .bright_black()
        .bold();

    println!("{start} {now} {time_sep} {log_type} {dot} {event_type} {arrow} {msg}");
}
