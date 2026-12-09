//! Shared `ScriptRunner` port, synchronous standard-library implementation, and bounded file I/O.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

use xdg_desktop_portal_gigas_core::ScriptInvocation;

use crate::cancel::CancelToken;
use crate::error::AppError;

/// Maximum bytes of child stderr retained for diagnostics.
pub const MAX_CAPTURED_STDERR_BYTES: usize = 16 * 1024;

/// Maximum bytes read from a portal script's output file (16 MiB).
pub const MAX_SCRIPT_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

/// Outcome of running a user portal script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    /// Exit status code, or `None` if terminated by a signal.
    pub exit_code: Option<i32>,
    /// `true` if the process was stopped because the request was cancelled.
    pub cancelled: bool,
    /// Bounded UTF-8-lossy stderr captured from the script.
    pub stderr: String,
}

impl RunOutcome {
    /// Returns `true` when the script exited normally with code `0` and was not cancelled.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        !self.cancelled && matches!(self.exit_code, Some(0))
    }
}

/// Port for executing a resolved portal [`ScriptInvocation`].
///
/// The binary crate supplies an async-backed runner that kills the subprocess immediately when
/// `cancel` fires; tests supply a hand-written fake.
pub trait ScriptRunner: Send + Sync {
    /// Runs `invocation` until it completes or `cancel` is triggered.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::ScriptSpawn`] if the script process cannot be started.
    fn run(
        &self,
        invocation: &ScriptInvocation,
        cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError>;
}

/// Synchronous [`ScriptRunner`] backed by [`std::process::Command`].
///
/// Runs the script directly (`execve`, never through a shell) with stdin detached and stderr
/// captured up to [`MAX_CAPTURED_STDERR_BYTES`].
#[derive(Debug, Clone, Copy, Default)]
pub struct StdScriptRunner;

impl ScriptRunner for StdScriptRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        if cancel.is_cancelled() {
            return Ok(RunOutcome {
                exit_code: None,
                cancelled: true,
                stderr: String::new(),
            });
        }

        let mut cmd = Command::new(&invocation.script);
        cmd.args(&invocation.args)
            .envs(&invocation.env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|source| AppError::ScriptSpawn {
            command: invocation.script.clone(),
            source,
        })?;

        let mut stderr_buf = Vec::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = (&mut stderr)
                .take(MAX_CAPTURED_STDERR_BYTES as u64)
                .read_to_end(&mut stderr_buf);
            // Keep draining so verbose scripts writing >16 KiB to stderr never receive SIGPIPE.
            let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        }

        let status = child.wait().map_err(|source| AppError::ScriptSpawn {
            command: invocation.script.clone(),
            source,
        })?;

        Ok(RunOutcome {
            exit_code: status.code(),
            cancelled: cancel.is_cancelled(),
            stderr: String::from_utf8_lossy(&stderr_buf).into_owned(),
        })
    }
}

/// Reads a script output file up to `max_bytes`, failing with [`AppError::OutputTooLarge`] if it
/// exceeds the bound.
///
/// # Errors
///
/// Returns [`AppError::ReadOutput`] or [`AppError::OutputTooLarge`].
pub fn read_bounded_output(path: &Path, max_bytes: usize) -> Result<String, AppError> {
    let file = File::open(path).map_err(|source| AppError::ReadOutput {
        path: path.to_path_buf(),
        source,
    })?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|source| AppError::ReadOutput {
            path: path.to_path_buf(),
            source,
        })?;
    if buf.len() > max_bytes {
        return Err(AppError::OutputTooLarge {
            path: path.to_path_buf(),
            max_bytes,
        });
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}
