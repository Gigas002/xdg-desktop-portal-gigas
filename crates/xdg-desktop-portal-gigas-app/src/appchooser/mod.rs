//! `AppChooser` use-case service (`org.freedesktop.impl.portal.AppChooser`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::appchooser::{
    AppChooserRequest, build_appchooser_invocation, format_choices_input, parse_appchooser_output,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`AppChooserService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppChooserConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `appchooser.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Result returned by [`AppChooserService::choose_application`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppChooserResult {
    /// Portal response code (`0` success, `1` cancelled, `2` other).
    pub response: PortalResponse,
    /// Chosen `.desktop` application ID (without `.desktop` suffix), when `Success`.
    pub choice: Option<String>,
}

/// Orchestrates `ChooseApplication` requests through a user script.
#[derive(Debug, Clone)]
pub struct AppChooserService<R> {
    config: AppChooserConfig,
    runner: R,
}

impl<R> AppChooserService<R> {
    /// Creates a new service instance.
    #[must_use]
    pub const fn new(config: AppChooserConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> AppChooserService<R> {
    /// Handles `org.freedesktop.impl.portal.AppChooser.ChooseApplication`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on script resolution, temp-file I/O, process failure, or malformed
    /// output.
    pub fn choose_application(
        &self,
        req: &AppChooserRequest,
        cancel: &CancelToken,
    ) -> Result<AppChooserResult, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;

        let mut choices_file =
            NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let formatted = format_choices_input(&req.choices);
        choices_file
            .write_all(formatted.as_bytes())
            .map_err(|source| AppError::TempFile { source })?;
        choices_file
            .flush()
            .map_err(|source| AppError::TempFile { source })?;

        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_appchooser_invocation(
            script.clone(),
            req,
            choices_file.path(),
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(AppChooserResult {
                response: PortalResponse::Cancelled,
                choice: None,
            });
        }
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }

        let raw = read_bounded_output(out_file.path(), MAX_SCRIPT_OUTPUT_BYTES)?;
        let Some(choice) = parse_appchooser_output(&raw)? else {
            return Ok(AppChooserResult {
                response: PortalResponse::Cancelled,
                choice: None,
            });
        };

        Ok(AppChooserResult {
            response: PortalResponse::Success,
            choice: Some(choice),
        })
    }
}

#[cfg(test)]
mod tests;
