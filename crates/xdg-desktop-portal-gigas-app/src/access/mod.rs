//! `Access` use-case service (`org.freedesktop.impl.portal.Access`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::access::{
    AccessDecision, AccessRequest, build_access_invocation, parse_access_output,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`AccessService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `access.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Result returned by [`AccessService::access_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessResult {
    /// Portal response code (`0` granted, `1` denied/cancelled, `2` error).
    pub response: PortalResponse,
}

/// Orchestrates `AccessDialog` permission prompts via a user script.
#[derive(Debug, Clone)]
pub struct AccessService<R> {
    config: AccessConfig,
    runner: R,
}

impl<R> AccessService<R> {
    /// Creates a new access dialog service.
    #[must_use]
    pub const fn new(config: AccessConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> AccessService<R> {
    /// Handles `org.freedesktop.impl.portal.Access.AccessDialog`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on script resolution, execution, or invalid decision token.
    pub fn access_dialog(
        &self,
        req: &AccessRequest,
        cancel: &CancelToken,
    ) -> Result<AccessResult, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_access_invocation(
            script.clone(),
            req,
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(AccessResult {
                response: PortalResponse::Cancelled,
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
        let response = match parse_access_output(&raw)? {
            AccessDecision::Granted => PortalResponse::Success,
            AccessDecision::Denied => PortalResponse::Cancelled,
        };
        Ok(AccessResult { response })
    }
}

#[cfg(test)]
mod tests;
