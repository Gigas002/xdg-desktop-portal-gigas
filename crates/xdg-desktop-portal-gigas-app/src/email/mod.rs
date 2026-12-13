//! `Email` use-case service (`org.freedesktop.impl.portal.Email`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::email::{
    EmailDecision, EmailFiles, EmailRequest, attachment_list, build_email_invocation, email_body,
    parse_email_output,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`EmailService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `email.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Hands mails to the user's mail client through `email.sh`.
#[derive(Debug, Clone)]
pub struct EmailService<R> {
    config: EmailConfig,
    runner: R,
}

fn temp_with(content: &[u8]) -> Result<NamedTempFile, AppError> {
    let mut file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
    file.write_all(content)
        .and_then(|()| file.flush())
        .map_err(|source| AppError::TempFile { source })?;
    Ok(file)
}

impl<R> EmailService<R> {
    /// Creates a new email service.
    #[must_use]
    pub const fn new(config: EmailConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> EmailService<R> {
    /// Handles `ComposeEmail`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for an attachment that isn't a local file, or when the script
    /// can't be resolved, fails, or writes something other than nothing or `cancel`.
    pub fn compose(
        &self,
        req: &EmailRequest,
        cancel: &CancelToken,
    ) -> Result<PortalResponse, AppError> {
        let attachments = temp_with(&attachment_list(&req.attachments)?)?;
        let body = temp_with(email_body(&req.body).as_bytes())?;
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let files = EmailFiles {
            out: out_file.path(),
            body: body.path(),
            attachments: attachments.path(),
        };
        let invocation = build_email_invocation(
            script.clone(),
            req,
            files,
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(PortalResponse::Cancelled);
        }
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }
        let raw = read_bounded_output(out_file.path(), MAX_SCRIPT_OUTPUT_BYTES)?;
        Ok(match parse_email_output(&raw)? {
            EmailDecision::Composed => PortalResponse::Success,
            EmailDecision::Cancelled => PortalResponse::Cancelled,
        })
    }
}

#[cfg(test)]
mod tests;
