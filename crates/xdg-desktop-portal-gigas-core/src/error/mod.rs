//! Domain error types for `xdg-desktop-portal-gigas-core`.

use thiserror::Error;

/// Domain errors returned by portal rules, URI encoding, and output parsing.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// A `file://` URI could not be parsed or decoded.
    #[error("invalid file URI '{input}': {reason}")]
    InvalidUri {
        /// The offending URI string (sanitized for display).
        input: String,
        /// Why the URI was rejected.
        reason: String,
    },

    /// A filesystem path failed domain validation.
    #[error("invalid path '{path}': {reason}")]
    InvalidPath {
        /// The offending path representation.
        path: String,
        /// Why the path was rejected.
        reason: String,
    },

    /// A D-Bus request handle object path was malformed.
    #[error("invalid request handle '{handle}': {reason}")]
    InvalidRequestHandle {
        /// The offending handle string.
        handle: String,
        /// Why the handle was rejected.
        reason: String,
    },

    /// A line read from the chooser output file was invalid.
    #[error("invalid chooser output on line {line}: {reason}")]
    InvalidOutputLine {
        /// 1-based line number in the output file.
        line: usize,
        /// Why the line was rejected.
        reason: String,
    },

    /// The selection returned by a chooser violated portal constraints.
    #[error("invalid file selection: {reason}")]
    InvalidSelection {
        /// Constraint violation details.
        reason: String,
    },

    /// The configured chooser script command was empty.
    #[error("chooser script command must not be empty")]
    EmptyScriptCommand,

    /// An incoming list exceeded safety bounds.
    #[error("too many files ({count} exceeds limit of {max})")]
    TooManyFiles {
        /// Number of items received.
        count: usize,
        /// Maximum allowed items.
        max: usize,
    },

    /// A color string could not be parsed into normalized RGB channels.
    #[error("invalid color '{input}': {reason}")]
    InvalidColor {
        /// The offending color string.
        input: String,
        /// Why the color string was rejected.
        reason: String,
    },

    /// A portal setting key or value failed domain validation.
    #[error("invalid setting '{key}': {reason}")]
    InvalidSettingValue {
        /// Setting key name.
        key: String,
        /// Validation failure details.
        reason: String,
    },
    /// A script wrote output that doesn't follow its contract.
    #[error("invalid {what} '{input}': {reason}")]
    InvalidScriptOutput {
        /// What the output was meant to be (`node id`, `screencast selection` ...).
        what: &'static str,
        /// The offending output, sanitized.
        input: String,
        /// Why it was rejected.
        reason: String,
    },
}

#[cfg(test)]
mod tests;
