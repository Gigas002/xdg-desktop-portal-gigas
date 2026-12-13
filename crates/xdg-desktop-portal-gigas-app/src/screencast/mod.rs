//! `ScreenCast` use-case service (`org.freedesktop.impl.portal.ScreenCast`).
//!
//! `screencast.sh` picks a source, writes it to `$XDP_GIGAS_OUT` and streams; its first
//! stdout line is the PipeWire node id. The script keeps running for the session: the
//! [`StreamRunner`] port hands back a process the caller holds until the session ends.

use std::collections::BTreeMap;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::screencast::{
    ScreenCastRequest, SourceType, build_screencast_invocation, parse_node_id, parse_selection,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, RunOutcome, read_bounded_output};

/// Runtime configuration for [`ScreenCastService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenCastConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `screencast.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// How a streaming script started.
#[derive(Debug)]
pub enum StreamStart<P> {
    /// It printed its first stdout line and keeps running as `process`.
    Streaming {
        /// The first line, without its newline.
        first_line: String,
        /// The running script: dropping it, or cancelling the token, stops it.
        process: P,
    },
    /// It exited (or was cancelled) before printing a line.
    Exited(RunOutcome),
}

/// Port for starting a script that keeps running after its first stdout line.
///
/// The binary supplies a runner whose process ends when the [`CancelToken`] fires; tests
/// supply a hand-written fake.
pub trait StreamRunner: Send + Sync {
    /// The running script the caller holds.
    type Process: Send;

    /// Starts `invocation` and waits for its first stdout line, its exit, or `cancel`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::ScriptSpawn`] if the script cannot be started.
    fn start(
        &self,
        invocation: &ScriptInvocation,
        cancel: &CancelToken,
    ) -> Result<StreamStart<Self::Process>, AppError>;
}

/// A stream the script started.
#[derive(Debug)]
pub struct ScreenCastStarted<P> {
    /// The PipeWire node id.
    pub node_id: u32,
    /// What the stream shows.
    pub source_type: SourceType,
    /// The restore text to hand back as `restore_data`: only when the app asked to keep
    /// the choice and the script wrote one.
    pub restore: Option<String>,
    /// The running script.
    pub process: P,
}

/// What [`ScreenCastService::start`] ended with.
#[derive(Debug)]
pub enum ScreenCastResult<P> {
    /// The script picked a source and streams it.
    Started(ScreenCastStarted<P>),
    /// The user picked nothing, or the request was closed.
    Cancelled,
}

/// Starts screencasts through `screencast.sh`.
#[derive(Debug, Clone)]
pub struct ScreenCastService<R> {
    config: ScreenCastConfig,
    runner: R,
}

impl<R> ScreenCastService<R> {
    /// Creates a new screencast service.
    #[must_use]
    pub const fn new(config: ScreenCastConfig, runner: R) -> Self {
        Self { config, runner }
    }

    /// Validates that the configured script exists and is executable.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the script is missing or not executable.
    pub fn validate_script(&self) -> Result<PathBuf, AppError> {
        resolve_script(&self.config.script, &self.config.script_dirs)
    }
}

impl<R: StreamRunner> ScreenCastService<R> {
    /// Handles `Start`: runs the script until it streams, and reads what it picked.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the script can't be resolved or started, fails, or writes
    /// output that breaks the contract; the script is stopped then.
    pub fn start(
        &self,
        req: &ScreenCastRequest,
        cancel: &CancelToken,
    ) -> Result<ScreenCastResult<R::Process>, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_screencast_invocation(
            script.clone(),
            req,
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;

        let (first_line, process) = match self.runner.start(&invocation, cancel)? {
            StreamStart::Streaming {
                first_line,
                process,
            } => (first_line, process),
            StreamStart::Exited(outcome) if outcome.cancelled || outcome.is_success() => {
                return Ok(ScreenCastResult::Cancelled);
            }
            StreamStart::Exited(outcome) => {
                return Err(AppError::ScriptFailed {
                    command: script,
                    status: outcome.exit_code,
                    stderr: outcome.stderr,
                });
            }
        };

        let started = parse_node_id(&first_line)
            .map_err(AppError::from)
            .and_then(|node_id| {
                let raw = read_bounded_output(out_file.path(), MAX_SCRIPT_OUTPUT_BYTES)?;
                let selection = parse_selection(&raw, req.types)?.ok_or_else(|| {
                    AppError::Core(
                        xdg_desktop_portal_gigas_core::CoreError::InvalidScriptOutput {
                            what: "screencast selection",
                            input: String::new(),
                            reason: "the script streams but wrote no selection to $XDP_GIGAS_OUT"
                                .into(),
                        },
                    )
                })?;
                Ok((node_id, selection))
            });
        match started {
            Ok((node_id, selection)) => {
                let restore = (req.persist_mode > 0 && !selection.restore.is_empty())
                    .then_some(selection.restore);
                Ok(ScreenCastResult::Started(ScreenCastStarted {
                    node_id,
                    source_type: selection.source_type,
                    restore,
                    process,
                }))
            }
            Err(err) => {
                cancel.cancel();
                drop(process);
                Err(err)
            }
        }
    }
}

#[cfg(test)]
mod tests;
