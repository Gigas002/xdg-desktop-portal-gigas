//! Use-case error types for `xdg-desktop-portal-gigas-app`.

use std::io;
use std::path::PathBuf;

use thiserror::Error;
use xdg_desktop_portal_gigas_core::CoreError;

/// Errors returned by portal use cases and IO adapters.
#[derive(Debug, Error)]
pub enum AppError {
    /// A domain validation or parsing rule failed.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// The configured chooser script could not be located.
    #[error(
        "chooser script '{}' not found (searched: {}); place an executable script there or set [filechooser].script in config.toml",
        script.display(),
        format_paths(searched)
    )]
    ScriptNotFound {
        /// Configured script name or path.
        script: PathBuf,
        /// Candidate paths checked during resolution.
        searched: Vec<PathBuf>,
    },

    /// The resolved chooser script exists but is not a regular file.
    #[error("chooser script '{}' is not a regular file", path.display())]
    ScriptNotRegularFile {
        /// Resolved path.
        path: PathBuf,
    },

    /// The resolved chooser script lacks execute permission.
    #[error("chooser script '{}' is not executable (set chmod +x)", path.display())]
    ScriptNotExecutable {
        /// Resolved path.
        path: PathBuf,
    },

    /// Spawning the chooser script process failed.
    #[error("failed to spawn chooser script '{}': {source}", command.display())]
    ScriptSpawn {
        /// Script path that failed to spawn.
        command: PathBuf,
        /// Underlying OS error.
        #[source]
        source: io::Error,
    },

    /// The chooser script exited with a non-zero status or signal.
    #[error("chooser script '{}' failed (status: {}){}", command.display(), format_status(*status), format_stderr(stderr))]
    ScriptFailed {
        /// Script path that failed.
        command: PathBuf,
        /// Exit code if the process exited normally, or `None` if terminated by signal.
        status: Option<i32>,
        /// Bounded stderr output captured from the script.
        stderr: String,
    },

    /// Creating a temporary output file failed.
    #[error("failed to create temporary chooser output file: {source}")]
    TempFile {
        /// Underlying IO error.
        #[source]
        source: io::Error,
    },

    /// Reading the chooser script's output file failed.
    #[error("failed to read chooser output file '{}': {source}", path.display())]
    ReadOutput {
        /// Output file path.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: io::Error,
    },

    /// The chooser script's output file exceeded the safety size bound.
    #[error(
        "chooser output file '{}' exceeds maximum allowed size of {max_bytes} bytes",
        path.display()
    )]
    OutputTooLarge {
        /// Output file path.
        path: PathBuf,
        /// Maximum allowed bytes.
        max_bytes: usize,
    },

    /// Creating the temporary save help/placeholder file failed.
    #[error("failed to create save placeholder file '{}': {source}", path.display())]
    HelpFile {
        /// Target placeholder path.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: io::Error,
    },

    /// Reading or writing portal state (such as `last_dir`) failed.
    #[error("failed to access portal state '{}': {source}", path.display())]
    StateIo {
        /// State file or directory path.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: io::Error,
    },

    /// The path selected by the chooser did not match the requested filesystem type.
    #[error("invalid selection '{}': {reason}", path.display())]
    InvalidTarget {
        /// Selected path.
        path: PathBuf,
        /// Why the target was rejected.
        reason: String,
    },
}

fn format_paths(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        return "none".to_string();
    }
    paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_status(status: Option<i32>) -> String {
    match status {
        Some(code) => code.to_string(),
        None => "terminated by signal".to_string(),
    }
}

fn format_stderr(stderr: &str) -> String {
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!(": {trimmed}")
    }
}

#[cfg(test)]
mod tests;
