//! Structured `tracing` subscriber setup writing diagnostics to stderr.

use std::io::{self, IsTerminal};

use tracing::level_filters::LevelFilter;

use crate::settings::{LogLevel, Settings};

/// Converts a resolved [`LogLevel`] to a [`tracing::level_filters::LevelFilter`].
#[must_use]
pub const fn to_level_filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
        LogLevel::Trace => LevelFilter::TRACE,
    }
}

/// Installs the global `tracing` subscriber once, writing to stderr.
pub fn init(settings: &Settings) {
    let _ = tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .with_max_level(to_level_filter(settings.log_level))
        .with_target(true)
        .try_init();
}

#[cfg(test)]
mod tests;
