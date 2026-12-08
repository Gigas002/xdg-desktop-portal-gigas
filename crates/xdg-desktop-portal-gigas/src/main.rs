//! `xdg-desktop-portal-gigas`: extensible script-driven XDG Desktop Portal daemon.

mod app;
mod cli;
mod config;
mod dbus;
mod error;
mod logger;
mod settings;

use std::io;
use std::process::ExitCode;

use clap::Parser;

use crate::cli::Cli;
use crate::error::CliError;
use crate::settings::SystemPaths;

fn main() -> ExitCode {
    match run_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(err.exit_code())
        }
    }
}

fn run_main() -> Result<(), CliError> {
    let cli = Cli::parse();
    let paths = SystemPaths::discover();
    let default_cfg = paths.default_config_file();
    let file_cfg = config::load(cli.config.as_deref(), cli.no_config, &default_cfg)?;
    let resolved = settings::resolve(&cli, file_cfg, &paths)?;
    logger::init(&resolved);
    app::run(&resolved, &mut io::stdout())
}
