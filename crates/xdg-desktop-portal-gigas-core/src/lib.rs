//! Domain rules, portal primitives, and URI codecs for `xdg-desktop-portal-gigas`.
//!
//! This crate performs no IO, D-Bus communication, or configuration loading.

pub mod counter;
pub mod error;
#[cfg(feature = "filechooser")]
pub mod filechooser;
pub mod greeting;
pub mod portal;
pub mod uri;

pub use counter::Counter;
pub use error::CoreError;
#[cfg(feature = "extra")]
pub use greeting::extra_greet;
pub use greeting::greet;
pub use portal::{PortalCapability, PortalResponse, RequestHandle, sanitize_text};
pub use uri::{decode_dbus_c_bytes, decode_file_uri, encode_file_uri};
