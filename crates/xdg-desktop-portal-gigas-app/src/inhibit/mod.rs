//! `Inhibit` use-case service (`org.freedesktop.impl.portal.Inhibit`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use xdg_desktop_portal_gigas_core::inhibit::{InhibitRequest, build_inhibit_invocation};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::ScriptRunner;

/// Runtime configuration for [`InhibitService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InhibitConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `inhibit.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Orchestrates `Inhibit` requests by running a user script until `CancelToken` fires.
#[derive(Debug, Clone)]
pub struct InhibitService<R> {
    config: InhibitConfig,
    runner: R,
}

impl<R> InhibitService<R> {
    /// Creates a new inhibit service.
    #[must_use]
    pub const fn new(config: InhibitConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> InhibitService<R> {
    /// Runs `inhibit.sh` until `cancel` is triggered (by `Request.Close`) or the script exits.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if script resolution fails or the script exits non-zero without being
    /// cancelled.
    pub fn run_inhibit(&self, req: &InhibitRequest, cancel: &CancelToken) -> Result<(), AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let invocation = build_inhibit_invocation(
            script.clone(),
            req,
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled || outcome.is_success() {
            return Ok(());
        }
        Err(AppError::ScriptFailed {
            command: script,
            status: outcome.exit_code,
            stderr: outcome.stderr,
        })
    }
}

#[cfg(test)]
mod tests;
