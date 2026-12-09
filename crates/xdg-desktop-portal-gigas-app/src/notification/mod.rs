//! `Notification` use-case service (`org.freedesktop.impl.portal.Notification`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use xdg_desktop_portal_gigas_core::notification::{
    AddNotificationRequest, RemoveNotificationRequest, build_add_invocation,
    build_remove_invocation,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::ScriptRunner;

/// Runtime configuration for [`NotificationService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `notification.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Orchestrates `AddNotification` and `RemoveNotification` via a user script.
#[derive(Debug, Clone)]
pub struct NotificationService<R> {
    config: NotificationConfig,
    runner: R,
}

impl<R> NotificationService<R> {
    /// Creates a new notification service.
    #[must_use]
    pub const fn new(config: NotificationConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> NotificationService<R> {
    /// Handles `org.freedesktop.impl.portal.Notification.AddNotification`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if script resolution or execution fails.
    pub fn add_notification(&self, req: &AddNotificationRequest) -> Result<(), AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let invocation = build_add_invocation(
            script.clone(),
            req,
            self.config.debug,
            &self.config.extra_env,
        )?;
        let outcome = self.runner.run(&invocation, &CancelToken::new())?;
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }
        Ok(())
    }

    /// Handles `org.freedesktop.impl.portal.Notification.RemoveNotification`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if script resolution or execution fails.
    pub fn remove_notification(&self, req: &RemoveNotificationRequest) -> Result<(), AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let invocation = build_remove_invocation(
            script.clone(),
            req,
            self.config.debug,
            &self.config.extra_env,
        )?;
        let outcome = self.runner.run(&invocation, &CancelToken::new())?;
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
