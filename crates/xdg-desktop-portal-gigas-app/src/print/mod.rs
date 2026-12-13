//! `Print` use-case service (`org.freedesktop.impl.portal.Print`).

use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::print::{
    PrintJob, PrintMode, PrintSettings, build_print_invocation, format_settings,
    parse_print_output, parse_settings,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Most `PreparePrint` tokens kept; the oldest goes first.
pub const MAX_PRINT_TOKENS: usize = 32;

/// Runtime configuration for [`PrintService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `print.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// What `PreparePrint` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrepareRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// The dialog's title.
    pub title: String,
    /// The app's current settings.
    pub settings: PrintSettings,
}

/// What `Print` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrintRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// The dialog's title.
    pub title: String,
    /// The token an earlier `PreparePrint` gave this app.
    pub token: Option<u32>,
}

/// The settings the user chose, and the token that hands them to `Print`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// The chosen settings.
    pub settings: PrintSettings,
    /// Pass to `Print` to print with them.
    pub token: u32,
}

#[derive(Debug, Default)]
struct Tokens {
    last: u32,
    entries: VecDeque<(u32, String, PrintSettings)>,
}

/// Prints through `print.sh`.
#[derive(Debug)]
pub struct PrintService<R> {
    config: PrintConfig,
    runner: R,
    tokens: Mutex<Tokens>,
}

fn temp_with(content: &[u8]) -> Result<NamedTempFile, AppError> {
    let mut file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
    file.write_all(content)
        .and_then(|()| file.flush())
        .map_err(|source| AppError::TempFile { source })?;
    Ok(file)
}

impl<R> PrintService<R> {
    /// Creates a new print service.
    #[must_use]
    pub fn new(config: PrintConfig, runner: R) -> Self {
        Self {
            config,
            runner,
            tokens: Mutex::default(),
        }
    }

    /// Validates that the configured script exists and is executable.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the script is missing or not executable.
    pub fn validate_script(&self) -> Result<PathBuf, AppError> {
        resolve_script(&self.config.script, &self.config.script_dirs)
    }

    fn issue(&self, app_id: &str, settings: PrintSettings) -> u32 {
        let mut tokens = self
            .tokens
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tokens.last = tokens.last.checked_add(1).unwrap_or(1);
        let token = tokens.last;
        if tokens.entries.len() == MAX_PRINT_TOKENS {
            tokens.entries.pop_front();
        }
        tokens
            .entries
            .push_back((token, app_id.to_owned(), settings));
        token
    }

    /// Takes the settings of `token` if this app was given it.
    fn redeem(&self, app_id: &str, token: u32) -> Option<PrintSettings> {
        let mut tokens = self
            .tokens
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let at = tokens
            .entries
            .iter()
            .position(|(t, app, _)| *t == token && app == app_id)?;
        tokens.entries.remove(at).map(|(_, _, settings)| settings)
    }
}

impl<R: ScriptRunner> PrintService<R> {
    fn run(&self, job: PrintJob<'_>, cancel: &CancelToken) -> Result<Option<String>, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let invocation = build_print_invocation(
            script.clone(),
            job,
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
        Ok(Some(read_bounded_output(job.out, MAX_SCRIPT_OUTPUT_BYTES)?))
    }

    /// Handles `PreparePrint`: `None` when the user cancelled.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the script can't be resolved, fails, or writes lines that
    /// aren't settings.
    pub fn prepare(
        &self,
        req: &PrepareRequest,
        cancel: &CancelToken,
    ) -> Result<Option<Prepared>, AppError> {
        let settings_file = temp_with(format_settings(&req.settings).as_bytes())?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let job = PrintJob {
            mode: PrintMode::Prepare,
            app_id: &req.app_id,
            title: &req.title,
            out: out_file.path(),
            settings: settings_file.path(),
            document: None,
        };
        let Some(raw) = self.run(job, cancel)? else {
            return Ok(None);
        };
        let Some(settings) = parse_settings(&raw)? else {
            return Ok(None);
        };
        let token = self.issue(&req.app_id, settings.clone());
        Ok(Some(Prepared { settings, token }))
    }

    /// Handles `Print`: copies `document` to a file the script prints.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the document can't be copied, or the script can't be
    /// resolved, fails, or answers something other than nothing or `cancel`.
    pub fn print(
        &self,
        req: &PrintRequest,
        document: &mut dyn Read,
        cancel: &CancelToken,
    ) -> Result<PortalResponse, AppError> {
        let settings = req
            .token
            .and_then(|token| self.redeem(&req.app_id, token))
            .unwrap_or_default();
        let settings_file = temp_with(format_settings(&settings).as_bytes())?;
        let mut document_file =
            NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        std::io::copy(document, &mut document_file)
            .and_then(|_| document_file.flush())
            .map_err(|source| AppError::TempFile { source })?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let job = PrintJob {
            mode: PrintMode::Print,
            app_id: &req.app_id,
            title: &req.title,
            out: out_file.path(),
            settings: settings_file.path(),
            document: Some(document_file.path()),
        };
        let Some(raw) = self.run(job, cancel)? else {
            return Ok(PortalResponse::Cancelled);
        };
        Ok(if parse_print_output(&raw)? {
            PortalResponse::Cancelled
        } else {
            PortalResponse::Success
        })
    }
}

#[cfg(test)]
mod tests;
