//! `ScriptRunner` re-exports for the `filechooser` module.

pub use crate::runner::{MAX_CAPTURED_STDERR_BYTES, RunOutcome, ScriptRunner, StdScriptRunner};

#[cfg(test)]
use crate::cancel::CancelToken;
#[cfg(test)]
use xdg_desktop_portal_gigas_core::filechooser::ScriptInvocation;

#[cfg(test)]
mod tests;
