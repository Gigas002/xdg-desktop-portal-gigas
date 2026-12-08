//! Use cases and ports for `xdg-desktop-portal-gigas`.
//!
//! Coordinates domain rules with filesystem and process ports while staying independent of CLI
//! parsing, TOML configuration, and D-Bus transport.

pub mod cancel;
pub mod clock;
pub mod error;
#[cfg(feature = "filechooser")]
pub mod filechooser;
pub mod session;
#[cfg(test)]
mod testing;

pub use cancel::CancelToken;
pub use clock::{Clock, ManualClock, SystemClock};
pub use error::AppError;
#[cfg(feature = "filechooser")]
pub use filechooser::{
    FileChooserConfig, FileChooserResult, FileChooserService, RunOutcome, ScriptRunner,
    StdScriptRunner,
};
pub use session::Session;
