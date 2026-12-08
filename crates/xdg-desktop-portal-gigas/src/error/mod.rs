//! CLI and daemon error types mapped to standard exit codes.

use std::io;
use std::path::PathBuf;

use thiserror::Error;
use xdg_desktop_portal_gigas_app::AppError;
use xdg_desktop_portal_gigas_core::CoreError;

/// Exit code for runtime, D-Bus, or validation failures.
pub const EXIT_FAILURE: u8 = 1;

/// Exit code for bad CLI usage or invalid/missing configuration files.
pub const EXIT_USAGE_OR_CONFIG: u8 = 2;

/// Top-level error type for the `xdg-desktop-portal-gigas` binary.
#[derive(Debug, Error)]
pub enum CliError {
    /// An explicit `--config` path does not exist.
    #[error("config file '{}' does not exist", path.display())]
    ConfigNotFound {
        /// Path provided by the user.
        path: PathBuf,
    },

    /// Reading a config file failed.
    #[error("cannot read config file '{}': {source}", path.display())]
    ConfigRead {
        /// Path that could not be read.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: io::Error,
    },

    /// Deserializing TOML config failed.
    #[error("invalid TOML in config file '{}': {message}", path.display())]
    ConfigParse {
        /// Path that failed to parse.
        path: PathBuf,
        /// Parser error message.
        message: String,
    },

    /// A setting value in config or CLI failed validation.
    #[error("invalid setting '{key}': {reason}")]
    InvalidSetting {
        /// Setting key name.
        key: String,
        /// Why the value was rejected.
        reason: String,
    },

    /// A domain rule failed.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// A portal use-case failed.
    #[error(transparent)]
    App(#[from] AppError),

    /// D-Bus connection, registration, or serving failed.
    #[error("D-Bus error: {0}")]
    Dbus(String),

    /// Writing program output failed.
    #[error("output error: {0}")]
    Io(#[from] io::Error),
}

impl CliError {
    /// Maps this error to its documented process exit code (`2` for config errors, `1` otherwise).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::ConfigNotFound { .. }
            | Self::ConfigRead { .. }
            | Self::ConfigParse { .. }
            | Self::InvalidSetting { .. } => EXIT_USAGE_OR_CONFIG,
            Self::Core(_) | Self::App(_) | Self::Dbus(_) | Self::Io(_) => EXIT_FAILURE,
        }
    }
}

#[cfg(test)]
mod tests;
