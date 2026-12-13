//! `Background` use-case service (`org.freedesktop.impl.portal.Background`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::background::{
    AppState, AutostartRequest, BackgroundJob, NotifyChoice, build_background_invocation,
    commandline_list, parse_app_states, parse_notify_choice,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`BackgroundService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `background.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Answers the Background portal through `background.sh`.
#[derive(Debug, Clone)]
pub struct BackgroundService<R> {
    config: BackgroundConfig,
    runner: R,
}

impl<R> BackgroundService<R> {
    /// Creates a new background service.
    #[must_use]
    pub const fn new(config: BackgroundConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> BackgroundService<R> {
    /// Runs one mode; `None` when the run was cancelled.
    fn run(
        &self,
        job: BackgroundJob<'_>,
        cancel: &CancelToken,
    ) -> Result<Option<String>, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_background_invocation(
            script.clone(),
            job,
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;
        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(None);
        }
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }
        Ok(Some(read_bounded_output(
            out_file.path(),
            MAX_SCRIPT_OUTPUT_BYTES,
        )?))
    }

    /// Handles `GetAppState`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the script can't be resolved, fails, or lists a state
    /// that doesn't exist.
    pub fn app_states(&self, cancel: &CancelToken) -> Result<BTreeMap<String, AppState>, AppError> {
        let raw = self
            .run(BackgroundJob::AppState, cancel)?
            .unwrap_or_default();
        Ok(parse_app_states(&raw)?)
    }

    /// Handles `NotifyBackground`; a closed request is `allow-once`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the script can't be resolved, fails, or answers something
    /// else.
    pub fn notify(
        &self,
        app_id: &str,
        name: &str,
        cancel: &CancelToken,
    ) -> Result<NotifyChoice, AppError> {
        let raw = self
            .run(BackgroundJob::Notify { app_id, name }, cancel)?
            .unwrap_or_default();
        Ok(parse_notify_choice(&raw)?)
    }

    /// Handles `EnableAutostart`: `true` when the script added the entry.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for an argument with a newline, or when the script can't be
    /// resolved or fails.
    pub fn autostart(
        &self,
        req: &AutostartRequest,
        cancel: &CancelToken,
    ) -> Result<bool, AppError> {
        let mut commandline_file =
            NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        commandline_file
            .write_all(commandline_list(&req.commandline)?.as_bytes())
            .and_then(|()| commandline_file.flush())
            .map_err(|source| AppError::TempFile { source })?;
        let job = BackgroundJob::Autostart {
            request: req,
            commandline_file: commandline_file.path(),
        };
        Ok(self.run(job, cancel)?.is_some() && req.enable)
    }
}

#[cfg(test)]
mod tests;
