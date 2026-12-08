//! Settings resolution pipeline: `CLI > config.toml > defaults`.
//!
//! No code below this module sees `Cli`, `FileConfig`, or config paths.

#[cfg(feature = "filechooser")]
use std::collections::BTreeMap;
use std::fmt;
#[cfg(feature = "filechooser")]
use std::path::Path;
use std::path::PathBuf;
use std::str::FromStr;

#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_app::FileChooserConfig;
#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_core::filechooser::StartDirMode;

use crate::cli::{Cli, LogLevelArg};
use crate::config::FileConfig;
use crate::error::CliError;

/// Application name used for XDG config and state subdirectories.
pub const APP_DIR_NAME: &str = "xdg-desktop-portal-gigas";

/// Default chooser script filename searched in the user's config directories.
#[cfg(feature = "filechooser")]
pub const DEFAULT_SCRIPT_NAME: &str = "chooser.sh";

/// Resolved daemon log verbosity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LogLevel {
    /// Only errors.
    Error,
    /// Warnings and errors (default).
    #[default]
    Warn,
    /// Informational lifecycle events.
    Info,
    /// Detailed request and script invocation diagnostics.
    Debug,
    /// Verbose tracing output.
    Trace,
}

impl LogLevel {
    /// Returns the lowercase string name of this level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    /// Returns `true` for `Debug` and `Trace`.
    #[cfg(feature = "filechooser")]
    #[must_use]
    pub const fn is_debug_or_more(self) -> bool {
        matches!(self, Self::Debug | Self::Trace)
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<LogLevelArg> for LogLevel {
    fn from(arg: LogLevelArg) -> Self {
        match arg {
            LogLevelArg::Error => Self::Error,
            LogLevelArg::Warn => Self::Warn,
            LogLevelArg::Info => Self::Info,
            LogLevelArg::Debug => Self::Debug,
            LogLevelArg::Trace => Self::Trace,
        }
    }
}

impl FromStr for LogLevel {
    type Err = CliError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "error" => Ok(Self::Error),
            "warn" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            _ => Err(CliError::InvalidSetting {
                key: "log_level".into(),
                reason: format!(
                    "unknown log level '{s}' (expected error, warn, info, debug, or trace)"
                ),
            }),
        }
    }
}

/// Platform XDG directories discovered once at startup (injectable in tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemPaths {
    /// Base XDG config directory (e.g. `~/.config`).
    pub config_dir: PathBuf,
    /// Base XDG state directory (e.g. `~/.local/state`).
    pub state_dir: PathBuf,
    /// User's home directory (fallback `/tmp`).
    pub home_dir: PathBuf,
}

impl SystemPaths {
    /// Discovers platform directories using `dirs`.
    #[must_use]
    pub fn discover() -> Self {
        let home_dir = dirs::home_dir().unwrap_or_else(std::env::temp_dir);
        let config_dir = dirs::config_dir().unwrap_or_else(|| home_dir.join(".config"));
        let state_dir = dirs::state_dir().unwrap_or_else(|| home_dir.join(".local/state"));
        Self {
            config_dir,
            state_dir,
            home_dir,
        }
    }

    /// Default path to `config.toml`.
    #[must_use]
    pub fn default_config_file(&self) -> PathBuf {
        self.app_config_dir().join("config.toml")
    }

    /// Application-specific config directory (`<config_dir>/xdg-desktop-portal-gigas`).
    #[must_use]
    pub fn app_config_dir(&self) -> PathBuf {
        self.config_dir.join(APP_DIR_NAME)
    }

    /// Application-specific state directory (`<state_dir>/xdg-desktop-portal-gigas`).
    #[cfg(feature = "filechooser")]
    #[must_use]
    pub fn app_state_dir(&self) -> PathBuf {
        self.state_dir.join(APP_DIR_NAME)
    }
}

/// Action selected on the command line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Action {
    /// Run the D-Bus portal daemon (default).
    #[default]
    RunDaemon,
    /// Print effective settings and exit 0.
    PrintConfig,
    /// Validate configuration and portal scripts, print summary, and exit.
    CheckConfig,
}

/// Fully resolved runtime settings consumed by `logger/`, `app/`, and `dbus/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Active log level.
    pub log_level: LogLevel,
    /// Whether to replace an existing D-Bus owner.
    pub replace: bool,
    /// Optional explicit D-Bus address.
    pub bus_address: Option<String>,
    /// Selected command action.
    pub action: Action,
    /// Resolved FileChooser configuration (present when the `filechooser` feature is enabled).
    #[cfg(feature = "filechooser")]
    pub filechooser: FileChooserConfig,
}

impl Settings {
    /// Constructs built-in default settings anchored to `paths`.
    #[must_use]
    pub fn default_with_paths(paths: &SystemPaths) -> Self {
        #[cfg(not(feature = "filechooser"))]
        let _ = paths;

        Self {
            log_level: LogLevel::default(),
            replace: false,
            bus_address: None,
            action: Action::RunDaemon,
            #[cfg(feature = "filechooser")]
            filechooser: FileChooserConfig {
                script: PathBuf::from(DEFAULT_SCRIPT_NAME),
                script_dirs: default_script_dirs(paths),
                default_dir: paths.home_dir.clone(),
                state_dir: paths.app_state_dir(),
                open_mode: StartDirMode::Suggested,
                save_mode: StartDirMode::Suggested,
                create_help_file: true,
                debug: false,
                extra_env: BTreeMap::new(),
            },
        }
    }
}

/// Merges `cli` over `file` over [`Settings::default_with_paths`].
///
/// # Errors
///
/// Returns [`CliError::InvalidSetting`] if any value in `file` fails domain validation.
pub fn resolve(
    cli: &Cli,
    file: Option<FileConfig>,
    paths: &SystemPaths,
) -> Result<Settings, CliError> {
    let mut settings = Settings::default_with_paths(paths);

    if let Some(cfg) = file {
        if let Some(level) = cfg.log_level {
            settings.log_level = level.parse()?;
        }

        #[cfg(feature = "filechooser")]
        if let Some(fc) = cfg.filechooser {
            if let Some(script) = fc.script {
                settings.filechooser.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(default_dir) = fc.default_dir {
                settings.filechooser.default_dir = expand_tilde(&default_dir, &paths.home_dir);
            }
            if let Some(open_mode) = fc.open_mode {
                settings.filechooser.open_mode =
                    open_mode.parse().map_err(|_| CliError::InvalidSetting {
                        key: "filechooser.open_mode".into(),
                        reason: format!(
                            "unknown mode '{open_mode}' (expected suggested, default, or last)"
                        ),
                    })?;
            }
            if let Some(save_mode) = fc.save_mode {
                settings.filechooser.save_mode =
                    save_mode.parse().map_err(|_| CliError::InvalidSetting {
                        key: "filechooser.save_mode".into(),
                        reason: format!(
                            "unknown mode '{save_mode}' (expected suggested, default, or last)"
                        ),
                    })?;
            }
            if let Some(create_help) = fc.create_help_file {
                settings.filechooser.create_help_file = create_help;
            }
            if let Some(env) = fc.env {
                settings.filechooser.extra_env = env;
            }
        }
    }

    // CLI overrides config file.
    if let Some(level) = cli.log_level {
        settings.log_level = level.into();
    }
    settings.replace = cli.replace;
    settings.bus_address = cli.bus_address.clone();
    settings.action = if cli.print_config {
        Action::PrintConfig
    } else if cli.check_config {
        Action::CheckConfig
    } else {
        Action::RunDaemon
    };

    #[cfg(feature = "filechooser")]
    {
        settings.filechooser.debug = settings.log_level.is_debug_or_more();
    }

    Ok(settings)
}

#[cfg(feature = "filechooser")]
fn default_script_dirs(paths: &SystemPaths) -> Vec<PathBuf> {
    let app_cfg = paths.app_config_dir();
    vec![app_cfg.clone(), app_cfg.join("scripts")]
}

/// Expands a leading `~` or `~/...` against `home_dir` without touching the real environment.
#[cfg(feature = "filechooser")]
#[must_use]
pub fn expand_tilde(raw: &str, home_dir: &Path) -> PathBuf {
    if raw == "~" {
        return home_dir.to_path_buf();
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        return home_dir.join(rest);
    }
    PathBuf::from(raw)
}

#[cfg(test)]
mod tests;
