//! Command-line argument definitions parsed only in `main`.

use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Log verbosity argument accepted by `--log-level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogLevelArg {
    /// Only errors.
    Error,
    /// Warnings and errors (default).
    Warn,
    /// Informational lifecycle events.
    Info,
    /// Detailed request and script invocation diagnostics.
    Debug,
    /// Verbose tracing output.
    Trace,
}

/// Extensible XDG Desktop Portal backend with script-driven terminal file chooser.
#[derive(Debug, Clone, Default, PartialEq, Eq, Parser)]
#[command(name = "xdg-desktop-portal-gigas", version, about)]
pub struct Cli {
    /// Path to a TOML configuration file (must exist).
    #[arg(
        short = 'c',
        long = "config",
        value_name = "PATH",
        conflicts_with = "no_config"
    )]
    pub config: Option<PathBuf>,

    /// Ignore the default configuration file (~/.config/xdg-desktop-portal-gigas/config.toml).
    #[arg(long = "no-config")]
    pub no_config: bool,

    /// Set log verbosity (overrides config file).
    #[arg(short = 'l', long = "log-level", value_enum)]
    pub log_level: Option<LogLevelArg>,

    /// Replace an already running org.freedesktop.impl.portal.desktop.gigas instance.
    #[arg(short = 'r', long = "replace")]
    pub replace: bool,

    /// Connect to a specific D-Bus address instead of the default user session bus.
    #[arg(long = "bus-address", value_name = "ADDR")]
    pub bus_address: Option<String>,

    /// Print resolved effective settings to stdout and exit.
    #[arg(long = "print-config", conflicts_with = "check_config")]
    pub print_config: bool,

    /// Validate configuration and configured portal script(s), print summary, and exit.
    #[arg(long = "check-config")]
    pub check_config: bool,
}

#[cfg(test)]
mod tests;
