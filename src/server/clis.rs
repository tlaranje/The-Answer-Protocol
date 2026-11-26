use clap::Parser;

use crate::logger::LogFormat;
use crate::{CONFIG_HOST, CONFIG_LOG_FORMAT, CONFIG_PORT, CONFIG_WORLD};

#[derive(Parser)]
#[command(name = "TAPServer")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(about = "TAPServer: The Answer Protocol - Server", long_about = None)]
pub struct Cli {
    #[arg(long, value_name = "PATH", help = concat!("Path to the world file (default: ", CONFIG_WORLD!("default"),", env: ", CONFIG_WORLD!("env"),")"))]
    pub world: Option<String>,

    #[arg(long, value_name = "HOST", help = concat!("IP address to listen (default: ", CONFIG_HOST!("default"),", env: ", CONFIG_HOST!("env"),")"))]
    pub host: Option<String>,

    #[arg(long, value_name = "PORT", help = concat!("Port to listen (default: ", CONFIG_PORT!("default"),", env: ", CONFIG_PORT!("env"),")"))]
    pub port: Option<String>,

    #[arg(long, value_name = "FORMAT", help = concat!("Log format: 'text' or 'json' (default: ", CONFIG_LOG_FORMAT!("default"),", env: ", CONFIG_LOG_FORMAT!("env"),")"))]
    pub log_format: Option<String>,
}

pub struct Config {
    pub world: String,
    pub world_from: String,
    pub host: String,
    pub host_from: String,
    pub port: String,
    pub port_from: String,
    pub log_format: LogFormat,
}

#[macro_export]
macro_rules! unwrap_cli_arg_or_env {
    ($arg:expr, $env:expr, $default:expr) => {{
        let mut v = $arg.as_deref().unwrap_or("").trim().to_string();
        let mut f = " from arg";
        if v.is_empty() {
            v.push_str(env::var($env).unwrap_or(String::new()).trim());
            f = " from env";
        }
        if v.is_empty() {
            v.push_str($default);
            f = ""
        }
        (v, f.to_string())
    }};
}

#[macro_export]
macro_rules! cli_unwrap {
    ($cli:expr) => {{
        let (world, world_from) =
            unwrap_cli_arg_or_env!($cli.world, CONFIG_WORLD!("env"), CONFIG_WORLD!("default"));
        let (host, host_from) =
            unwrap_cli_arg_or_env!($cli.host, CONFIG_HOST!("env"), CONFIG_HOST!("default"));
        let (port, port_from) =
            unwrap_cli_arg_or_env!($cli.port, CONFIG_PORT!("env"), CONFIG_PORT!("default"));
        let (log_format_str, _) = unwrap_cli_arg_or_env!(
            $cli.log_format,
            CONFIG_LOG_FORMAT!("env"),
            CONFIG_LOG_FORMAT!("default")
        );
        let log_format = $crate::logger::LogFormat::parse(&log_format_str);

        Config {
            world,
            world_from,
            host,
            host_from,
            port,
            port_from,
            log_format,
        }
    }};
}
