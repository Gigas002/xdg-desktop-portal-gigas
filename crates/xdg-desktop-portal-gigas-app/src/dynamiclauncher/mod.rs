//! `DynamicLauncher` use-case service (`org.freedesktop.impl.portal.DynamicLauncher`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::dynamiclauncher::{
    LauncherJob, LauncherRequest, build_dynamiclauncher_invocation, parse_prepare_output,
    parse_token_output,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`DynamicLauncherService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicLauncherConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `dynamiclauncher.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Answers the DynamicLauncher portal through `dynamiclauncher.sh`.
#[derive(Debug, Clone)]
pub struct DynamicLauncherService<R> {
    config: DynamicLauncherConfig,
    runner: R,
}

impl<R> DynamicLauncherService<R> {
    /// Creates a new dynamic launcher service.
    #[must_use]
    pub const fn new(config: DynamicLauncherConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> DynamicLauncherService<R> {
    /// Runs one mode; `None` when the run was cancelled.
    fn run(&self, job: LauncherJob<'_>, cancel: &CancelToken) -> Result<Option<String>, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_dynamiclauncher_invocation(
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

    /// Handles `PrepareInstall`: the launcher's name, or `None` when the user cancelled.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the icon can't be written or the script can't be resolved
    /// or fails.
    pub fn prepare(
        &self,
        req: &LauncherRequest,
        icon: Option<&[u8]>,
        cancel: &CancelToken,
    ) -> Result<Option<String>, AppError> {
        let icon_file = match icon {
            Some(bytes) => {
                let mut file =
                    NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
                file.write_all(bytes)
                    .and_then(|()| file.flush())
                    .map_err(|source| AppError::TempFile { source })?;
                Some(file)
            }
            None => None,
        };
        let job = LauncherJob::Prepare {
            request: req,
            icon_file: icon_file.as_ref().map(NamedTempFile::path),
        };
        Ok(self
            .run(job, cancel)?
            .and_then(|raw| parse_prepare_output(&raw, req)))
    }

    /// Handles `RequestInstallToken`: `true` only when the script wrote `allow`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the script can't be resolved or fails; the caller denies.
    pub fn grants_token(&self, app_id: &str, cancel: &CancelToken) -> Result<bool, AppError> {
        Ok(self
            .run(LauncherJob::Token { app_id }, cancel)?
            .is_some_and(|raw| parse_token_output(&raw)))
    }
}

#[cfg(test)]
mod tests;
