//! TOML configuration file discovery and strict deserialization (`deny_unknown_fields`).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;

use crate::error::CliError;

/// Raw TOML configuration file (every field optional; precedence is applied in `settings/`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileConfig {
    /// Optional daemon log level (`error`, `warn`, `info`, `debug`, `trace`).
    pub log_level: Option<String>,
    /// Optional `[filechooser]` section.
    pub filechooser: Option<FileChooserFileConfig>,
}

/// Raw `[filechooser]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileChooserFileConfig {
    /// Script name or path.
    pub script: Option<String>,
    /// Fallback starting directory (`~` supported).
    pub default_dir: Option<String>,
    /// Start directory mode for `OpenFile`.
    pub open_mode: Option<String>,
    /// Start directory mode for `SaveFile` and `SaveFiles`.
    pub save_mode: Option<String>,
    /// Whether to create a temporary save placeholder file with instructions.
    pub create_help_file: Option<bool>,
    /// Extra environment variables passed to the chooser script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Loads and deserializes the TOML configuration file according to CLI flags.
///
/// - When `no_config` is `true`, returns `Ok(None)`.
/// - When `explicit_path` is `Some`, the file must exist or [`CliError::ConfigNotFound`] is
///   returned.
/// - Otherwise reads `default_path` if present, returning `Ok(None)` if it does not exist.
///
/// # Errors
///
/// Returns [`CliError::ConfigNotFound`], [`CliError::ConfigRead`], or [`CliError::ConfigParse`].
pub fn load(
    explicit_path: Option<&Path>,
    no_config: bool,
    default_path: &Path,
) -> Result<Option<FileConfig>, CliError> {
    if no_config {
        return Ok(None);
    }

    let (path, required) = match explicit_path {
        Some(p) => (p, true),
        None => (default_path, false),
    };

    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            if required {
                return Err(CliError::ConfigNotFound {
                    path: path.to_path_buf(),
                });
            }
            return Ok(None);
        }
        Err(source) => {
            return Err(CliError::ConfigRead {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    parse_str(&content, path).map(Some)
}

/// Parses a TOML string into [`FileConfig`], attaching `path` to any parse error.
///
/// # Errors
///
/// Returns [`CliError::ConfigParse`] if the TOML is malformed or contains unknown keys.
pub fn parse_str(content: &str, path: &Path) -> Result<FileConfig, CliError> {
    toml::from_str(content).map_err(|err| CliError::ConfigParse {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

#[cfg(test)]
mod tests;
