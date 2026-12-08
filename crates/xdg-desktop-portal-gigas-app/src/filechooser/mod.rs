//! Use cases and ports for the `org.freedesktop.impl.portal.FileChooser` backend.

pub mod help_file;
pub mod resolver;
pub mod runner;
pub mod service;
pub mod state;

pub use help_file::HelpFileGuard;
pub use resolver::resolve_script;
pub use runner::{MAX_CAPTURED_STDERR_BYTES, RunOutcome, ScriptRunner, StdScriptRunner};
pub use service::{FileChooserConfig, FileChooserResult, FileChooserService};
pub use state::StateStore;
