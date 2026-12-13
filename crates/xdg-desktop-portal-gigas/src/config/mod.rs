//! TOML configuration file discovery and strict deserialization (`deny_unknown_fields`).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;

use crate::error::CliError;

/// Raw TOML configuration file (every field optional; precedence is applied in `settings/`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileConfig {
    /// Optional daemon log level (`error`, `warn`, `info`, `debug`, `trace`).
    pub log_level: Option<String>,
    /// Optional `[filechooser]` section.
    pub filechooser: Option<FileChooserFileConfig>,
    /// Optional `[screenshot]` section.
    pub screenshot: Option<ScreenshotFileConfig>,
    /// Optional `[appchooser]` section.
    pub appchooser: Option<AppChooserFileConfig>,
    /// Optional `[wallpaper]` section.
    pub wallpaper: Option<WallpaperFileConfig>,
    /// Optional `[notification]` section.
    pub notification: Option<NotificationFileConfig>,
    /// Optional `[access]` section.
    pub access: Option<AccessFileConfig>,
    /// Optional `[settings]` section.
    pub settings: Option<SettingsFileConfig>,
    /// Optional `[inhibit]` section.
    pub inhibit: Option<InhibitFileConfig>,
    /// Optional `[background]` section.
    pub background: Option<BackgroundFileConfig>,
    /// Optional `[print]` section.
    pub print: Option<PrintFileConfig>,
    /// Optional `[account]` section.
    pub account: Option<AccountFileConfig>,
    /// Optional `[email]` section.
    pub email: Option<EmailFileConfig>,
    /// Optional `[screencast]` section.
    pub screencast: Option<ScreenCastFileConfig>,
    /// Optional `[lockdown]` section.
    pub lockdown: Option<LockdownFileConfig>,
    /// Optional `[dynamiclauncher]` section.
    pub dynamiclauncher: Option<DynamicLauncherFileConfig>,
}

/// Raw `[filechooser]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileChooserFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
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

/// Raw `[screenshot]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenshotFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path for `Screenshot` (default `"screenshot.sh"`).
    pub script: Option<String>,
    /// Script name or path for `PickColor` (default `"colorpicker.sh"`).
    pub colorpicker_script: Option<String>,
    /// Directory where suggested output screenshot files are written (`~` supported).
    pub save_dir: Option<String>,
    /// Extra environment variables passed to screenshot and colorpicker scripts.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[appchooser]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppChooserFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"appchooser.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[wallpaper]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallpaperFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"wallpaper.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[notification]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"notification.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[access]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"access.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[settings]` TOML section (`org.freedesktop.impl.portal.Settings`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Appearance color-scheme preference (`default`, `dark`, or `light`).
    pub color_scheme: Option<String>,
    /// Optional hex accent color (`#RRGGBB`).
    pub accent_color: Option<String>,
    /// Appearance contrast preference (`normal` or `high`).
    pub contrast: Option<String>,
    /// Optional dynamic override script (`settings.sh`).
    pub script: Option<String>,
    /// Extra environment variables passed to the optional override script.
    pub env: Option<BTreeMap<String, String>>,
    /// Additional custom setting namespaces (e.g. `org.gnome.desktop.interface`).
    pub namespaces: Option<BTreeMap<String, BTreeMap<String, toml::Value>>>,
}

/// Raw `[inhibit]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InhibitFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"inhibit.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[screencast]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenCastFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"screencast.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[email]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmailFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"email.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[account]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"account.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[print]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"print.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[background]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"background.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[dynamiclauncher]` TOML section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DynamicLauncherFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// Script name or path (default `"dynamiclauncher.sh"`).
    pub script: Option<String>,
    /// Extra environment variables passed to the script.
    pub env: Option<BTreeMap<String, String>>,
}

/// Raw `[lockdown]` TOML section: what the Lockdown portal reports as disabled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockdownFileConfig {
    /// Whether this portal is active at runtime (default `true`).
    pub enabled: Option<bool>,
    /// `disable-printing` (default `false`).
    pub disable_printing: Option<bool>,
    /// `disable-save-to-disk` (default `false`).
    pub disable_save_to_disk: Option<bool>,
    /// `disable-application-handlers` (default `false`).
    pub disable_application_handlers: Option<bool>,
    /// `disable-location` (default `false`).
    pub disable_location: Option<bool>,
    /// `disable-camera` (default `false`).
    pub disable_camera: Option<bool>,
    /// `disable-microphone` (default `false`).
    pub disable_microphone: Option<bool>,
    /// `disable-sound-output` (default `false`).
    pub disable_sound_output: Option<bool>,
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
