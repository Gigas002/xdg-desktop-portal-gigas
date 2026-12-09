//! `FileChooser` use-case service coordinating script resolution, state, help files, and execution.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::filechooser::{
    ChooserMode, OpenFileRequest, SaveFileRequest, SaveFilesRequest, ScriptContext,
    ScriptInvocation, StartDirMode, build_save_files_paths, candidate_start_dirs,
    parse_chooser_output, resolve_save_target_name,
};
use xdg_desktop_portal_gigas_core::{PortalResponse, encode_file_uri};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::filechooser::help_file::HelpFileGuard;
use crate::filechooser::resolver::resolve_script;
use crate::filechooser::runner::ScriptRunner;
use crate::filechooser::state::StateStore;

/// Maximum bytes read from a chooser script's output file (16 MiB).
pub const MAX_OUTPUT_FILE_BYTES: usize = 16 * 1024 * 1024;

/// Runtime configuration for [`FileChooserService`] (plain values, no CLI or TOML types).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChooserConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Configured script filename or path (not hardcoded to any file manager).
    pub script: PathBuf,
    /// Directories searched in priority order when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Fallback directory when suggested or last directory is unavailable.
    pub default_dir: PathBuf,
    /// Directory where runtime state (`last_dir`) is persisted.
    pub state_dir: PathBuf,
    /// Starting directory strategy for `OpenFile`.
    pub open_mode: StartDirMode,
    /// Starting directory strategy for `SaveFile` and `SaveFiles`.
    pub save_mode: StartDirMode,
    /// Whether to create a temporary placeholder file with save instructions for `SaveFile`.
    pub create_help_file: bool,
    /// Whether debug mode is forwarded to the script (`--debug`, `XDP_GIGAS_DEBUG=1`).
    pub debug: bool,
    /// Extra environment variables passed to the chooser script.
    pub extra_env: BTreeMap<String, String>,
}

/// Result returned by a `FileChooser` portal method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChooserResult {
    /// Portal response code (`0` success, `1` cancelled, `2` other).
    pub response: PortalResponse,
    /// Selected `file://` URIs (populated when `response == PortalResponse::Success`).
    pub uris: Vec<String>,
}

impl FileChooserResult {
    /// Constructs a successful response with `uris`.
    #[must_use]
    pub const fn success(uris: Vec<String>) -> Self {
        Self {
            response: PortalResponse::Success,
            uris,
        }
    }

    /// Constructs a cancelled response with no URIs.
    #[must_use]
    pub const fn cancelled() -> Self {
        Self {
            response: PortalResponse::Cancelled,
            uris: Vec::new(),
        }
    }
}

/// Orchestrates `OpenFile`, `SaveFile`, and `SaveFiles` requests using an injected [`ScriptRunner`].
#[derive(Debug, Clone)]
pub struct FileChooserService<R> {
    config: FileChooserConfig,
    state: StateStore,
    runner: R,
}

impl<R> FileChooserService<R> {
    /// Creates a new service instance from resolved configuration and a script runner port.
    #[must_use]
    pub fn new(config: FileChooserConfig, runner: R) -> Self {
        let state = StateStore::new(config.state_dir.clone());
        Self {
            config,
            state,
            runner,
        }
    }

    /// Validates that the configured chooser script exists and is executable, returning its path.
    ///
    /// # Errors
    ///
    /// Returns an [`AppError`] if the script is missing, not a regular file, or not executable.
    pub fn validate_script(&self) -> Result<PathBuf, AppError> {
        resolve_script(&self.config.script, &self.config.script_dirs)
    }

    fn resolve_start_dir(&self, mode: StartDirMode, suggested: Option<&Path>) -> PathBuf {
        let last_dir = if mode == StartDirMode::Last {
            match self.state.read_last_dir() {
                Ok(dir) => dir,
                Err(err) => {
                    tracing::warn!(error = %err, "could not read last_dir state; falling back");
                    None
                }
            }
        } else {
            None
        };

        let candidates = candidate_start_dirs(
            mode,
            suggested,
            last_dir.as_deref(),
            &self.config.default_dir,
        );
        for dir in candidates {
            if dir.is_dir() {
                return dir;
            }
        }

        let fallback = std::env::temp_dir();
        tracing::warn!(
            default_dir = %self.config.default_dir.display(),
            fallback = %fallback.display(),
            "no candidate start directory exists; using system temp directory"
        );
        fallback
    }
}

impl<R: ScriptRunner> FileChooserService<R> {
    /// Handles an `org.freedesktop.impl.portal.FileChooser.OpenFile` request.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the script cannot be resolved or fails, or if the script writes
    /// invalid output.
    pub fn open_file(
        &self,
        req: &OpenFileRequest,
        cancel: &CancelToken,
    ) -> Result<FileChooserResult, AppError> {
        let script = self.validate_script()?;
        let start_dir =
            self.resolve_start_dir(self.config.open_mode, req.current_folder.as_deref());
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;

        let ctx = ScriptContext {
            mode: ChooserMode::Open,
            multiple: req.multiple,
            directory: req.directory,
            path: &start_dir,
            out_file: out_file.path(),
            title: &req.title,
            app_id: &req.app_id,
            current_name: None,
            accept_label: req.accept_label.as_deref(),
            debug: self.config.debug,
        };
        let invocation = ScriptInvocation::build(script, &ctx, &self.config.extra_env)?;

        tracing::debug!(
            script = %invocation.script.display(),
            start_dir = %start_dir.display(),
            multiple = req.multiple,
            directory = req.directory,
            "invoking chooser script for OpenFile"
        );

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            tracing::info!("OpenFile request cancelled");
            return Ok(FileChooserResult::cancelled());
        }
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: invocation.script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }

        let raw = read_bounded_output(out_file.path(), MAX_OUTPUT_FILE_BYTES)?;
        let selected = parse_chooser_output(&raw, ChooserMode::Open, req.multiple)?;
        if selected.is_empty() {
            tracing::info!("OpenFile cancelled (empty chooser selection)");
            return Ok(FileChooserResult::cancelled());
        }

        if self.config.open_mode == StartDirMode::Last
            && let Some(last) = selected.last()
        {
            self.state.record_selection(last);
        }

        let uris = encode_paths(&selected)?;
        tracing::info!(count = uris.len(), "OpenFile succeeded");
        Ok(FileChooserResult::success(uris))
    }

    /// Handles an `org.freedesktop.impl.portal.FileChooser.SaveFile` request.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the script or help file fails, or if the selection is invalid
    /// (such as selecting multiple paths or a directory).
    pub fn save_file(
        &self,
        req: &SaveFileRequest,
        cancel: &CancelToken,
    ) -> Result<FileChooserResult, AppError> {
        let script = self.validate_script()?;
        let suggested_dir = req
            .current_folder
            .as_deref()
            .or_else(|| req.current_file.as_deref().and_then(Path::parent));
        let start_dir = self.resolve_start_dir(self.config.save_mode, suggested_dir);
        let filename =
            resolve_save_target_name(req.current_file.as_deref(), req.current_name.as_deref());

        let (help_guard, target_path) = if self.config.create_help_file {
            let guard = HelpFileGuard::create(&start_dir, &filename)?;
            let path = guard.path().to_path_buf();
            (Some(guard), path)
        } else {
            (None, start_dir.join(&filename))
        };

        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let ctx = ScriptContext {
            mode: ChooserMode::Save,
            multiple: false,
            directory: false,
            path: &target_path,
            out_file: out_file.path(),
            title: &req.title,
            app_id: &req.app_id,
            current_name: Some(&filename),
            accept_label: req.accept_label.as_deref(),
            debug: self.config.debug,
        };
        let invocation = ScriptInvocation::build(script, &ctx, &self.config.extra_env)?;

        tracing::debug!(
            script = %invocation.script.display(),
            target = %target_path.display(),
            create_help_file = self.config.create_help_file,
            "invoking chooser script for SaveFile"
        );

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            tracing::info!("SaveFile request cancelled");
            return Ok(FileChooserResult::cancelled());
        }
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: invocation.script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }

        let raw = read_bounded_output(out_file.path(), MAX_OUTPUT_FILE_BYTES)?;
        let mut selected = parse_chooser_output(&raw, ChooserMode::Save, false)?;
        let Some(chosen) = selected.pop() else {
            tracing::info!("SaveFile cancelled (empty chooser selection)");
            return Ok(FileChooserResult::cancelled());
        };

        if chosen.is_dir() {
            return Err(AppError::InvalidTarget {
                path: chosen,
                reason: "selected SaveFile target is a directory".into(),
            });
        }

        if let Some(guard) = help_guard {
            if chosen == guard.path() {
                guard.keep();
            } else {
                drop(guard);
            }
        }

        if self.config.save_mode == StartDirMode::Last {
            self.state.record_selection(&chosen);
        }

        let uris = encode_paths(&[chosen])?;
        tracing::info!("SaveFile succeeded");
        Ok(FileChooserResult::success(uris))
    }

    /// Handles an `org.freedesktop.impl.portal.FileChooser.SaveFiles` request.
    ///
    /// Asks the chooser script to select a destination directory, then maps each requested
    /// filename safely into that directory (avoiding path traversal and collisions).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the script fails, the chosen target is not an existing directory,
    /// or filename sanitization fails.
    pub fn save_files(
        &self,
        req: &SaveFilesRequest,
        cancel: &CancelToken,
    ) -> Result<FileChooserResult, AppError> {
        let script = self.validate_script()?;
        let start_dir =
            self.resolve_start_dir(self.config.save_mode, req.current_folder.as_deref());
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;

        let ctx = ScriptContext {
            mode: ChooserMode::SaveFiles,
            multiple: false,
            directory: true,
            path: &start_dir,
            out_file: out_file.path(),
            title: &req.title,
            app_id: &req.app_id,
            current_name: None,
            accept_label: req.accept_label.as_deref(),
            debug: self.config.debug,
        };
        let invocation = ScriptInvocation::build(script, &ctx, &self.config.extra_env)?;

        tracing::debug!(
            script = %invocation.script.display(),
            start_dir = %start_dir.display(),
            file_count = req.files.len(),
            "invoking chooser script for SaveFiles"
        );

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            tracing::info!("SaveFiles request cancelled");
            return Ok(FileChooserResult::cancelled());
        }
        if !outcome.is_success() {
            return Err(AppError::ScriptFailed {
                command: invocation.script,
                status: outcome.exit_code,
                stderr: outcome.stderr,
            });
        }

        let raw = read_bounded_output(out_file.path(), MAX_OUTPUT_FILE_BYTES)?;
        let mut selected = parse_chooser_output(&raw, ChooserMode::SaveFiles, false)?;
        let Some(chosen_dir) = selected.pop() else {
            tracing::info!("SaveFiles cancelled (empty chooser selection)");
            return Ok(FileChooserResult::cancelled());
        };

        if !chosen_dir.is_dir() {
            return Err(AppError::InvalidTarget {
                path: chosen_dir,
                reason: "selected SaveFiles target must be an existing directory".into(),
            });
        }

        let targets = build_save_files_paths(&chosen_dir, &req.files, |p| p.exists())?;
        if self.config.save_mode == StartDirMode::Last {
            self.state.record_selection(&chosen_dir);
        }

        let uris = encode_paths(&targets)?;
        tracing::info!(count = uris.len(), "SaveFiles succeeded");
        Ok(FileChooserResult::success(uris))
    }
}

fn read_bounded_output(path: &Path, max_bytes: usize) -> Result<Vec<u8>, AppError> {
    let file = File::open(path).map_err(|source| AppError::ReadOutput {
        path: path.to_path_buf(),
        source,
    })?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|source| AppError::ReadOutput {
            path: path.to_path_buf(),
            source,
        })?;
    if buf.len() > max_bytes {
        return Err(AppError::OutputTooLarge {
            path: path.to_path_buf(),
            max_bytes,
        });
    }
    Ok(buf)
}

fn encode_paths(paths: &[PathBuf]) -> Result<Vec<String>, AppError> {
    let mut uris = Vec::with_capacity(paths.len());
    for path in paths {
        uris.push(encode_file_uri(path_to_bytes(path))?);
    }
    Ok(uris)
}

#[cfg(unix)]
fn path_to_bytes(path: &Path) -> &[u8] {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes()
}

#[cfg(not(unix))]
fn path_to_bytes(path: &Path) -> &[u8] {
    path.to_str().unwrap_or_default().as_bytes()
}

#[cfg(test)]
mod tests;
