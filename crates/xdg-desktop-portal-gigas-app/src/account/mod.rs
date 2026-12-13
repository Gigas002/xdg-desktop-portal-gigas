//! `Account` use-case service (`org.freedesktop.impl.portal.Account`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::account::{
    AccountRequest, UserInformation, build_account_invocation, parse_account_output,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`AccountService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `account.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Answers `GetUserInformation` through `account.sh`.
#[derive(Debug, Clone)]
pub struct AccountService<R> {
    config: AccountConfig,
    runner: R,
}

impl<R> AccountService<R> {
    /// Creates a new account service.
    #[must_use]
    pub const fn new(config: AccountConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> AccountService<R> {
    /// Handles `GetUserInformation`: `None` when the user declined or the request closed.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the script can't be resolved, fails, or writes lines that
    /// break the contract.
    pub fn user_information(
        &self,
        req: &AccountRequest,
        cancel: &CancelToken,
    ) -> Result<Option<UserInformation>, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_account_invocation(
            script.clone(),
            req,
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
        let raw = read_bounded_output(out_file.path(), MAX_SCRIPT_OUTPUT_BYTES)?;
        Ok(parse_account_output(&raw)?)
    }
}

#[cfg(test)]
mod tests;
