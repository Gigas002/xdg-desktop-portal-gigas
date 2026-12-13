//! Domain rules, portal primitives, and URI codecs for `xdg-desktop-portal-gigas`.
//!
//! This crate performs no IO, D-Bus communication, or configuration loading.

#[cfg(feature = "access")]
pub mod access;
#[cfg(feature = "account")]
pub mod account;
#[cfg(feature = "appchooser")]
pub mod appchooser;
#[cfg(feature = "background")]
pub mod background;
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
pub mod portal;
#[cfg(feature = "print")]
pub mod print;
#[cfg(feature = "screencast")]
pub mod screencast;
#[cfg(feature = "screenshot")]
pub mod screenshot;
pub mod script;
#[cfg(feature = "settings")]
pub mod settings;
pub mod uri;
#[cfg(feature = "wallpaper")]
pub mod wallpaper;

pub use error::CoreError;
pub use portal::{PortalCapability, PortalResponse, RequestHandle, sanitize_text};
pub use script::ScriptInvocation;
pub use uri::{decode_dbus_c_bytes, decode_file_uri, encode_file_uri};
