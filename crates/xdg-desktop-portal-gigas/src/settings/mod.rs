//! Settings resolution pipeline: `CLI > config.toml > defaults`.
//!
//! No code below this module sees `Cli`, `FileConfig`, or config paths.

#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
use std::collections::BTreeMap;
use std::fmt;
#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
use std::path::Path;
use std::path::PathBuf;
use std::str::FromStr;

#[cfg(feature = "access")]
use xdg_desktop_portal_gigas_app::AccessConfig;
#[cfg(feature = "account")]
use xdg_desktop_portal_gigas_app::AccountConfig;
#[cfg(feature = "appchooser")]
use xdg_desktop_portal_gigas_app::AppChooserConfig;
#[cfg(feature = "background")]
use xdg_desktop_portal_gigas_app::BackgroundConfig;
#[cfg(feature = "dynamiclauncher")]
use xdg_desktop_portal_gigas_app::DynamicLauncherConfig;
#[cfg(feature = "email")]
use xdg_desktop_portal_gigas_app::EmailConfig;
#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_app::FileChooserConfig;
#[cfg(feature = "inhibit")]
use xdg_desktop_portal_gigas_app::InhibitConfig;
#[cfg(feature = "lockdown")]
use xdg_desktop_portal_gigas_app::LockdownConfig;
#[cfg(feature = "notification")]
use xdg_desktop_portal_gigas_app::NotificationConfig;
#[cfg(feature = "print")]
use xdg_desktop_portal_gigas_app::PrintConfig;
#[cfg(feature = "screencast")]
use xdg_desktop_portal_gigas_app::ScreenCastConfig;
#[cfg(feature = "screenshot")]
use xdg_desktop_portal_gigas_app::ScreenshotConfig;
#[cfg(feature = "settings")]
use xdg_desktop_portal_gigas_app::SettingsConfig;
#[cfg(feature = "wallpaper")]
use xdg_desktop_portal_gigas_app::WallpaperConfig;
#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_core::filechooser::StartDirMode;
#[cfg(feature = "settings")]
use xdg_desktop_portal_gigas_core::settings::{
    ColorScheme, Contrast, SettingValue, SettingsStore, parse_accent_color,
};

use crate::cli::{Cli, LogLevelArg};
use crate::config::FileConfig;
use crate::error::CliError;

/// Application name used for XDG config, cache, and state subdirectories.
pub const APP_DIR_NAME: &str = "xdg-desktop-portal-gigas";

/// Default file chooser script filename.
#[cfg(feature = "filechooser")]
pub const DEFAULT_SCRIPT_NAME: &str = "chooser.sh";

/// Default screenshot capture script filename.
#[cfg(feature = "screenshot")]
pub const DEFAULT_SCREENSHOT_SCRIPT_NAME: &str = "screenshot.sh";

/// Default color picker script filename.
#[cfg(feature = "screenshot")]
pub const DEFAULT_COLORPICKER_SCRIPT_NAME: &str = "colorpicker.sh";

/// Default application chooser script filename.
#[cfg(feature = "appchooser")]
pub const DEFAULT_APPCHOOSER_SCRIPT_NAME: &str = "appchooser.sh";

/// Default wallpaper script filename.
#[cfg(feature = "wallpaper")]
pub const DEFAULT_WALLPAPER_SCRIPT_NAME: &str = "wallpaper.sh";

/// Default notification script filename.
#[cfg(feature = "notification")]
pub const DEFAULT_NOTIFICATION_SCRIPT_NAME: &str = "notification.sh";

/// Default access dialog script filename.
#[cfg(feature = "access")]
pub const DEFAULT_ACCESS_SCRIPT_NAME: &str = "access.sh";

/// Default inhibit script filename.
#[cfg(feature = "inhibit")]
pub const DEFAULT_INHIBIT_SCRIPT_NAME: &str = "inhibit.sh";

/// Default screencast script filename.
#[cfg(feature = "screencast")]
pub const DEFAULT_SCREENCAST_SCRIPT_NAME: &str = "screencast.sh";

/// Default email script filename.
#[cfg(feature = "email")]
pub const DEFAULT_EMAIL_SCRIPT_NAME: &str = "email.sh";

/// Default account script filename.
#[cfg(feature = "account")]
pub const DEFAULT_ACCOUNT_SCRIPT_NAME: &str = "account.sh";

/// Default print script filename.
#[cfg(feature = "print")]
pub const DEFAULT_PRINT_SCRIPT_NAME: &str = "print.sh";

/// Default background script filename.
#[cfg(feature = "background")]
pub const DEFAULT_BACKGROUND_SCRIPT_NAME: &str = "background.sh";

/// Default dynamiclauncher script filename.
#[cfg(feature = "dynamiclauncher")]
pub const DEFAULT_DYNAMICLAUNCHER_SCRIPT_NAME: &str = "dynamiclauncher.sh";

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
    #[cfg(any(
        feature = "filechooser",
        feature = "screenshot",
        feature = "appchooser",
        feature = "wallpaper",
        feature = "notification",
        feature = "access",
        feature = "settings",
        feature = "inhibit",
        feature = "screencast",
        feature = "email",
        feature = "account",
        feature = "print",
        feature = "background",
        feature = "dynamiclauncher",
    ))]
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
    /// Base XDG cache directory (e.g. `~/.cache`).
    pub cache_dir: PathBuf,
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
        let cache_dir = dirs::cache_dir().unwrap_or_else(|| home_dir.join(".cache"));
        Self {
            config_dir,
            state_dir,
            cache_dir,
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

    /// Application-specific cache directory (`<cache_dir>/xdg-desktop-portal-gigas`).
    #[cfg(feature = "screenshot")]
    #[must_use]
    pub fn app_cache_dir(&self) -> PathBuf {
        self.cache_dir.join(APP_DIR_NAME)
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
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Active log level.
    pub log_level: LogLevel,
    /// Whether to replace an existing D-Bus owner.
    pub replace: bool,
    /// Optional explicit D-Bus address.
    pub bus_address: Option<String>,
    /// Selected command action.
    pub action: Action,
    /// Resolved FileChooser configuration.
    #[cfg(feature = "filechooser")]
    pub filechooser: FileChooserConfig,
    /// Resolved Screenshot & PickColor configuration.
    #[cfg(feature = "screenshot")]
    pub screenshot: ScreenshotConfig,
    /// Resolved AppChooser configuration.
    #[cfg(feature = "appchooser")]
    pub appchooser: AppChooserConfig,
    /// Resolved Wallpaper configuration.
    #[cfg(feature = "wallpaper")]
    pub wallpaper: WallpaperConfig,
    /// Resolved Notification configuration.
    #[cfg(feature = "notification")]
    pub notification: NotificationConfig,
    /// Resolved Access dialog configuration.
    #[cfg(feature = "access")]
    pub access: AccessConfig,
    /// Resolved Settings portal configuration.
    #[cfg(feature = "settings")]
    pub settings_portal: SettingsConfig,
    /// Resolved Inhibit portal configuration.
    #[cfg(feature = "inhibit")]
    pub inhibit: InhibitConfig,
    /// Resolved Background portal configuration.
    #[cfg(feature = "background")]
    pub background: BackgroundConfig,
    /// Resolved DynamicLauncher portal configuration.
    #[cfg(feature = "dynamiclauncher")]
    pub dynamiclauncher: DynamicLauncherConfig,
    /// Resolved Print portal configuration.
    #[cfg(feature = "print")]
    pub print: PrintConfig,
    /// Resolved Account portal configuration.
    #[cfg(feature = "account")]
    pub account: AccountConfig,
    /// Resolved Email portal configuration.
    #[cfg(feature = "email")]
    pub email: EmailConfig,
    /// Resolved ScreenCast portal configuration.
    #[cfg(feature = "screencast")]
    pub screencast: ScreenCastConfig,
    /// Resolved Lockdown portal configuration.
    #[cfg(feature = "lockdown")]
    pub lockdown: LockdownConfig,
}

impl Settings {
    /// Constructs built-in default settings anchored to `paths`.
    #[must_use]
    pub fn default_with_paths(paths: &SystemPaths) -> Self {
        #[cfg(not(any(
            feature = "filechooser",
            feature = "screenshot",
            feature = "appchooser",
            feature = "wallpaper",
            feature = "notification",
            feature = "access",
            feature = "settings",
            feature = "inhibit",
            feature = "screencast",
            feature = "email",
            feature = "account",
            feature = "print",
            feature = "background",
            feature = "dynamiclauncher",
        )))]
        let _ = paths;

        #[cfg(any(
            feature = "filechooser",
            feature = "screenshot",
            feature = "appchooser",
            feature = "wallpaper",
            feature = "notification",
            feature = "access",
            feature = "settings",
            feature = "inhibit",
            feature = "screencast",
            feature = "email",
            feature = "account",
            feature = "print",
            feature = "background",
            feature = "dynamiclauncher",
        ))]
        let script_dirs = default_script_dirs(paths);

        Self {
            log_level: LogLevel::default(),
            replace: false,
            bus_address: None,
            action: Action::RunDaemon,
            #[cfg(feature = "filechooser")]
            filechooser: FileChooserConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                default_dir: paths.home_dir.clone(),
                state_dir: paths.app_state_dir(),
                open_mode: StartDirMode::Suggested,
                save_mode: StartDirMode::Suggested,
                create_help_file: true,
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "screenshot")]
            screenshot: ScreenshotConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_SCREENSHOT_SCRIPT_NAME),
                colorpicker_script: PathBuf::from(DEFAULT_COLORPICKER_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                save_dir: paths.app_cache_dir().join("screenshots"),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "appchooser")]
            appchooser: AppChooserConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_APPCHOOSER_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "wallpaper")]
            wallpaper: WallpaperConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_WALLPAPER_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "notification")]
            notification: NotificationConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_NOTIFICATION_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "access")]
            access: AccessConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_ACCESS_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "settings")]
            settings_portal: SettingsConfig {
                enabled: true,
                store: SettingsStore::from_appearance(
                    ColorScheme::Default,
                    None,
                    Contrast::Normal,
                    BTreeMap::new(),
                ),
                script: None,
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "inhibit")]
            inhibit: InhibitConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_INHIBIT_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "background")]
            background: BackgroundConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_BACKGROUND_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "dynamiclauncher")]
            dynamiclauncher: DynamicLauncherConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_DYNAMICLAUNCHER_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "print")]
            print: PrintConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_PRINT_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "account")]
            account: AccountConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_ACCOUNT_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "email")]
            email: EmailConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_EMAIL_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "screencast")]
            screencast: ScreenCastConfig {
                enabled: true,
                script: PathBuf::from(DEFAULT_SCREENCAST_SCRIPT_NAME),
                script_dirs: script_dirs.clone(),
                debug: false,
                extra_env: BTreeMap::new(),
            },
            #[cfg(feature = "lockdown")]
            lockdown: LockdownConfig::default(),
        }
    }

    /// Returns the list of D-Bus interface names that are both compiled and enabled at runtime.
    #[must_use]
    pub fn enabled_interfaces(&self) -> Vec<&'static str> {
        #[allow(unused_mut)]
        let mut out = Vec::new();
        #[cfg(feature = "filechooser")]
        if self.filechooser.enabled {
            out.push("org.freedesktop.impl.portal.FileChooser");
        }
        #[cfg(feature = "screenshot")]
        if self.screenshot.enabled {
            out.push("org.freedesktop.impl.portal.Screenshot");
        }
        #[cfg(feature = "appchooser")]
        if self.appchooser.enabled {
            out.push("org.freedesktop.impl.portal.AppChooser");
        }
        #[cfg(feature = "wallpaper")]
        if self.wallpaper.enabled {
            out.push("org.freedesktop.impl.portal.Wallpaper");
        }
        #[cfg(feature = "notification")]
        if self.notification.enabled {
            out.push("org.freedesktop.impl.portal.Notification");
        }
        #[cfg(feature = "access")]
        if self.access.enabled {
            out.push("org.freedesktop.impl.portal.Access");
        }
        #[cfg(feature = "settings")]
        if self.settings_portal.enabled {
            out.push("org.freedesktop.impl.portal.Settings");
        }
        #[cfg(feature = "inhibit")]
        if self.inhibit.enabled {
            out.push("org.freedesktop.impl.portal.Inhibit");
        }
        #[cfg(feature = "background")]
        if self.background.enabled {
            out.push("org.freedesktop.impl.portal.Background");
        }
        #[cfg(feature = "dynamiclauncher")]
        if self.dynamiclauncher.enabled {
            out.push("org.freedesktop.impl.portal.DynamicLauncher");
        }
        #[cfg(feature = "print")]
        if self.print.enabled {
            out.push("org.freedesktop.impl.portal.Print");
        }
        #[cfg(feature = "account")]
        if self.account.enabled {
            out.push("org.freedesktop.impl.portal.Account");
        }
        #[cfg(feature = "email")]
        if self.email.enabled {
            out.push("org.freedesktop.impl.portal.Email");
        }
        #[cfg(feature = "screencast")]
        if self.screencast.enabled {
            out.push("org.freedesktop.impl.portal.ScreenCast");
        }
        #[cfg(feature = "lockdown")]
        if self.lockdown.enabled {
            out.push("org.freedesktop.impl.portal.Lockdown");
        }
        out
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
            if let Some(enabled) = fc.enabled {
                settings.filechooser.enabled = enabled;
            }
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

        #[cfg(feature = "screenshot")]
        if let Some(sc) = cfg.screenshot {
            if let Some(enabled) = sc.enabled {
                settings.screenshot.enabled = enabled;
            }
            if let Some(script) = sc.script {
                settings.screenshot.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(picker) = sc.colorpicker_script {
                settings.screenshot.colorpicker_script = expand_tilde(&picker, &paths.home_dir);
            }
            if let Some(save_dir) = sc.save_dir {
                settings.screenshot.save_dir = expand_tilde(&save_dir, &paths.home_dir);
            }
            if let Some(env) = sc.env {
                settings.screenshot.extra_env = env;
            }
        }

        #[cfg(feature = "appchooser")]
        if let Some(ac) = cfg.appchooser {
            if let Some(enabled) = ac.enabled {
                settings.appchooser.enabled = enabled;
            }
            if let Some(script) = ac.script {
                settings.appchooser.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = ac.env {
                settings.appchooser.extra_env = env;
            }
        }

        #[cfg(feature = "wallpaper")]
        if let Some(wp) = cfg.wallpaper {
            if let Some(enabled) = wp.enabled {
                settings.wallpaper.enabled = enabled;
            }
            if let Some(script) = wp.script {
                settings.wallpaper.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = wp.env {
                settings.wallpaper.extra_env = env;
            }
        }

        #[cfg(feature = "notification")]
        if let Some(nt) = cfg.notification {
            if let Some(enabled) = nt.enabled {
                settings.notification.enabled = enabled;
            }
            if let Some(script) = nt.script {
                settings.notification.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = nt.env {
                settings.notification.extra_env = env;
            }
        }

        #[cfg(feature = "access")]
        if let Some(ax) = cfg.access {
            if let Some(enabled) = ax.enabled {
                settings.access.enabled = enabled;
            }
            if let Some(script) = ax.script {
                settings.access.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = ax.env {
                settings.access.extra_env = env;
            }
        }

        #[cfg(feature = "settings")]
        if let Some(st) = cfg.settings {
            if let Some(enabled) = st.enabled {
                settings.settings_portal.enabled = enabled;
            }
            let color_scheme = match st.color_scheme {
                Some(raw) => raw.parse().map_err(|err| CliError::InvalidSetting {
                    key: "settings.color_scheme".into(),
                    reason: format!("{err}"),
                })?,
                None => ColorScheme::Default,
            };
            let accent_color = match st.accent_color {
                Some(raw) if !raw.trim().is_empty() => Some(parse_accent_color(&raw).map_err(
                    |err| CliError::InvalidSetting {
                        key: "settings.accent_color".into(),
                        reason: format!("{err}"),
                    },
                )?),
                _ => None,
            };
            let contrast = match st.contrast {
                Some(raw) => raw.parse().map_err(|err| CliError::InvalidSetting {
                    key: "settings.contrast".into(),
                    reason: format!("{err}"),
                })?,
                None => Contrast::Normal,
            };
            let mut extra_namespaces = BTreeMap::new();
            if let Some(ns_map) = st.namespaces {
                for (ns, kv) in ns_map {
                    let mut parsed_kv = BTreeMap::new();
                    for (k, v) in kv {
                        let sv = toml_to_setting_value(&ns, &k, v)?;
                        parsed_kv.insert(k, sv);
                    }
                    extra_namespaces.insert(ns, parsed_kv);
                }
            }
            settings.settings_portal.store = SettingsStore::from_appearance(
                color_scheme,
                accent_color,
                contrast,
                extra_namespaces,
            );
            if let Some(script) = st.script
                && !script.trim().is_empty()
            {
                settings.settings_portal.script = Some(expand_tilde(&script, &paths.home_dir));
            }
            if let Some(env) = st.env {
                settings.settings_portal.extra_env = env;
            }
        }

        #[cfg(feature = "inhibit")]
        if let Some(inhibit_cfg) = cfg.inhibit {
            if let Some(enabled) = inhibit_cfg.enabled {
                settings.inhibit.enabled = enabled;
            }
            if let Some(script) = inhibit_cfg.script {
                settings.inhibit.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = inhibit_cfg.env {
                settings.inhibit.extra_env = env;
            }
        }

        #[cfg(feature = "background")]
        if let Some(section) = cfg.background {
            if let Some(enabled) = section.enabled {
                settings.background.enabled = enabled;
            }
            if let Some(script) = section.script {
                settings.background.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = section.env {
                settings.background.extra_env = env;
            }
        }

        #[cfg(feature = "dynamiclauncher")]
        if let Some(section) = cfg.dynamiclauncher {
            if let Some(enabled) = section.enabled {
                settings.dynamiclauncher.enabled = enabled;
            }
            if let Some(script) = section.script {
                settings.dynamiclauncher.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = section.env {
                settings.dynamiclauncher.extra_env = env;
            }
        }

        #[cfg(feature = "print")]
        if let Some(section) = cfg.print {
            if let Some(enabled) = section.enabled {
                settings.print.enabled = enabled;
            }
            if let Some(script) = section.script {
                settings.print.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = section.env {
                settings.print.extra_env = env;
            }
        }

        #[cfg(feature = "account")]
        if let Some(section) = cfg.account {
            if let Some(enabled) = section.enabled {
                settings.account.enabled = enabled;
            }
            if let Some(script) = section.script {
                settings.account.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = section.env {
                settings.account.extra_env = env;
            }
        }

        #[cfg(feature = "email")]
        if let Some(section) = cfg.email {
            if let Some(enabled) = section.enabled {
                settings.email.enabled = enabled;
            }
            if let Some(script) = section.script {
                settings.email.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = section.env {
                settings.email.extra_env = env;
            }
        }

        #[cfg(feature = "screencast")]
        if let Some(section) = cfg.screencast {
            if let Some(enabled) = section.enabled {
                settings.screencast.enabled = enabled;
            }
            if let Some(script) = section.script {
                settings.screencast.script = expand_tilde(&script, &paths.home_dir);
            }
            if let Some(env) = section.env {
                settings.screencast.extra_env = env;
            }
        }

        #[cfg(feature = "lockdown")]
        if let Some(section) = cfg.lockdown {
            let lockdown = &mut settings.lockdown;
            let switches = &mut lockdown.switches;
            for (value, target) in [
                (section.enabled, &mut lockdown.enabled),
                (section.disable_printing, &mut switches.printing),
                (section.disable_save_to_disk, &mut switches.save_to_disk),
                (
                    section.disable_application_handlers,
                    &mut switches.application_handlers,
                ),
                (section.disable_location, &mut switches.location),
                (section.disable_camera, &mut switches.camera),
                (section.disable_microphone, &mut switches.microphone),
                (section.disable_sound_output, &mut switches.sound_output),
            ] {
                if let Some(value) = value {
                    *target = value;
                }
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

    #[cfg(any(
        feature = "filechooser",
        feature = "screenshot",
        feature = "appchooser",
        feature = "wallpaper",
        feature = "notification",
        feature = "access",
        feature = "settings",
        feature = "inhibit",
        feature = "screencast",
        feature = "email",
        feature = "account",
        feature = "print",
        feature = "background",
        feature = "dynamiclauncher",
    ))]
    let is_debug = settings.log_level.is_debug_or_more();

    #[cfg(feature = "filechooser")]
    {
        settings.filechooser.debug = is_debug;
    }
    #[cfg(feature = "screenshot")]
    {
        settings.screenshot.debug = is_debug;
    }
    #[cfg(feature = "appchooser")]
    {
        settings.appchooser.debug = is_debug;
    }
    #[cfg(feature = "wallpaper")]
    {
        settings.wallpaper.debug = is_debug;
    }
    #[cfg(feature = "notification")]
    {
        settings.notification.debug = is_debug;
    }
    #[cfg(feature = "access")]
    {
        settings.access.debug = is_debug;
    }
    #[cfg(feature = "settings")]
    {
        settings.settings_portal.debug = is_debug;
    }
    #[cfg(feature = "inhibit")]
    {
        settings.inhibit.debug = is_debug;
    }
    #[cfg(feature = "background")]
    {
        settings.background.debug = is_debug;
    }
    #[cfg(feature = "dynamiclauncher")]
    {
        settings.dynamiclauncher.debug = is_debug;
    }
    #[cfg(feature = "print")]
    {
        settings.print.debug = is_debug;
    }
    #[cfg(feature = "account")]
    {
        settings.account.debug = is_debug;
    }
    #[cfg(feature = "email")]
    {
        settings.email.debug = is_debug;
    }
    #[cfg(feature = "screencast")]
    {
        settings.screencast.debug = is_debug;
    }

    Ok(settings)
}

#[cfg(feature = "settings")]
fn toml_to_setting_value(
    namespace: &str,
    key: &str,
    value: toml::Value,
) -> Result<SettingValue, CliError> {
    match value {
        toml::Value::String(s) => Ok(SettingValue::Str(s)),
        toml::Value::Boolean(b) => Ok(SettingValue::Bool(b)),
        toml::Value::Integer(n) => {
            if let Ok(u) = u32::try_from(n) {
                Ok(SettingValue::U32(u))
            } else {
                Ok(SettingValue::I64(n))
            }
        }
        toml::Value::Float(f) => {
            if f.is_finite() {
                Ok(SettingValue::F64(f))
            } else {
                Err(CliError::InvalidSetting {
                    key: format!("settings.namespaces.{namespace}.{key}"),
                    reason: "float setting value must be finite".into(),
                })
            }
        }
        other => Err(CliError::InvalidSetting {
            key: format!("settings.namespaces.{namespace}.{key}"),
            reason: format!(
                "unsupported TOML type '{}' (expected string, boolean, integer, or float)",
                other.type_str()
            ),
        }),
    }
}

#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
fn default_script_dirs(paths: &SystemPaths) -> Vec<PathBuf> {
    let app_cfg = paths.app_config_dir();
    vec![app_cfg.clone(), app_cfg.join("scripts")]
}

/// Expands a leading `~` or `~/...` against `home_dir` without touching the real environment.
#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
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
