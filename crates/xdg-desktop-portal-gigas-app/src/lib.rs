//! Use cases and ports for `xdg-desktop-portal-gigas`.
//!
//! Coordinates domain rules with filesystem and process ports while staying independent of CLI
//! parsing, TOML configuration, and D-Bus transport.

#[cfg(feature = "access")]
pub mod access;
#[cfg(feature = "account")]
pub mod account;
#[cfg(feature = "appchooser")]
pub mod appchooser;
#[cfg(feature = "background")]
pub mod background;
pub mod cancel;
#[cfg(feature = "dynamiclauncher")]
pub mod dynamiclauncher;
#[cfg(feature = "email")]
pub mod email;
pub mod error;
#[cfg(feature = "filechooser")]
pub mod filechooser;
#[cfg(feature = "inhibit")]
pub mod inhibit;
#[cfg(feature = "lockdown")]
pub mod lockdown;
#[cfg(feature = "notification")]
pub mod notification;
#[cfg(feature = "print")]
pub mod print;
pub mod resolver;
pub mod runner;
#[cfg(feature = "screencast")]
pub mod screencast;
#[cfg(feature = "screenshot")]
pub mod screenshot;
#[cfg(feature = "settings")]
pub mod settings;
#[cfg(test)]
mod testing;
#[cfg(feature = "wallpaper")]
pub mod wallpaper;

#[cfg(feature = "access")]
pub use access::{AccessConfig, AccessResult, AccessService};
#[cfg(feature = "account")]
pub use account::{AccountConfig, AccountService};
#[cfg(feature = "appchooser")]
pub use appchooser::{AppChooserConfig, AppChooserResult, AppChooserService};
#[cfg(feature = "background")]
pub use background::{BackgroundConfig, BackgroundService};
pub use cancel::CancelToken;
#[cfg(feature = "dynamiclauncher")]
pub use dynamiclauncher::{DynamicLauncherConfig, DynamicLauncherService};
#[cfg(feature = "email")]
pub use email::{EmailConfig, EmailService};
pub use error::AppError;
#[cfg(feature = "filechooser")]
pub use filechooser::{FileChooserConfig, FileChooserResult, FileChooserService};
#[cfg(feature = "inhibit")]
pub use inhibit::{InhibitConfig, InhibitService};
#[cfg(feature = "lockdown")]
pub use lockdown::{LockdownConfig, LockdownSwitches};
#[cfg(feature = "notification")]
pub use notification::{NotificationConfig, NotificationService};
#[cfg(feature = "print")]
pub use print::{
    MAX_PRINT_TOKENS, PrepareRequest, Prepared, PrintConfig, PrintRequest, PrintService,
};
pub use resolver::resolve_script;
pub use runner::{
    MAX_CAPTURED_STDERR_BYTES, MAX_SCRIPT_OUTPUT_BYTES, RunOutcome, ScriptRunner, StdScriptRunner,
};
#[cfg(feature = "screencast")]
pub use screencast::{
    ScreenCastConfig, ScreenCastResult, ScreenCastService, ScreenCastStarted, StreamRunner,
    StreamStart,
};
#[cfg(feature = "screenshot")]
pub use screenshot::{PickColorResult, ScreenshotConfig, ScreenshotResult, ScreenshotService};
#[cfg(feature = "settings")]
pub use settings::{SettingsConfig, SettingsService};
#[cfg(feature = "wallpaper")]
pub use wallpaper::{WallpaperConfig, WallpaperResult, WallpaperService};
