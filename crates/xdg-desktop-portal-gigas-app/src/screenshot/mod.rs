//! `Screenshot` and `PickColor` use-case service (`org.freedesktop.impl.portal.Screenshot`).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tempfile::{Builder, NamedTempFile};
use xdg_desktop_portal_gigas_core::screenshot::{
    PickColorRequest, RgbColor, ScreenshotRequest, build_colorpicker_invocation,
    build_screenshot_invocation, parse_color_output, parse_screenshot_output,
};
use xdg_desktop_portal_gigas_core::{PortalResponse, encode_file_uri};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`ScreenshotService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path for `Screenshot` (default `screenshot.sh`).
    pub script: PathBuf,
    /// Script filename or path for `PickColor` (default `colorpicker.sh`).
    pub colorpicker_script: PathBuf,
    /// Directories searched when a script is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Directory where suggested output screenshot files (`XDP_GIGAS_IMAGE_OUT`) are placed.
    pub save_dir: PathBuf,
    /// Whether debug mode is forwarded to scripts.
    pub debug: bool,
    /// Extra environment variables passed to both scripts.
    pub extra_env: BTreeMap<String, String>,
}

/// Result returned by [`ScreenshotService::screenshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotResult {
    /// Portal response code (`0` success, `1` cancelled, `2` other).
    pub response: PortalResponse,
    /// Captured image `file://` URI (populated on `Success`).
    pub uri: Option<String>,
}

/// Result returned by [`ScreenshotService::pick_color`].
#[derive(Debug, Clone, PartialEq)]
pub struct PickColorResult {
    /// Portal response code (`0` success, `1` cancelled, `2` other).
    pub response: PortalResponse,
    /// Selected normalized sRGB color (populated on `Success`).
    pub color: Option<RgbColor>,
}

/// Coordinates screenshot capture and color picking via separate user scripts.
#[derive(Debug, Clone)]
pub struct ScreenshotService<R> {
    config: ScreenshotConfig,
    runner: R,
}

impl<R> ScreenshotService<R> {
    /// Creates a new screenshot service with resolved configuration and a script runner port.
    #[must_use]
    pub const fn new(config: ScreenshotConfig, runner: R) -> Self {
        Self { config, runner }
    }

    /// Validates that both `script` and `colorpicker_script` exist and are executable.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if either script cannot be resolved or is not executable.
    pub fn validate_scripts(&self) -> Result<(PathBuf, PathBuf), AppError> {
        let shot = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let picker = resolve_script(&self.config.colorpicker_script, &self.config.script_dirs)?;
        Ok((shot, picker))
    }
}

impl<R: ScriptRunner> ScreenshotService<R> {
    /// Handles `org.freedesktop.impl.portal.Screenshot.Screenshot`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if script resolution, temp-file creation, process execution, or
    /// output validation fails.
    pub fn screenshot(
        &self,
        req: &ScreenshotRequest,
        cancel: &CancelToken,
    ) -> Result<ScreenshotResult, AppError> {
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        fs::create_dir_all(&self.config.save_dir).map_err(|source| AppError::StateIo {
            path: self.config.save_dir.clone(),
            source,
        })?;

        let image_file = Builder::new()
            .prefix("screenshot-")
            .suffix(".png")
            .tempfile_in(&self.config.save_dir)
            .map_err(|source| AppError::StateIo {
                path: self.config.save_dir.clone(),
                source,
            })?;
        let image_out = image_file.path().to_path_buf();

        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_screenshot_invocation(
            script.clone(),
            req,
            &image_out,
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(ScreenshotResult {
                response: PortalResponse::Cancelled,
                uri: None,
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
        let Some(path) = parse_screenshot_output(&raw)? else {
            return Ok(ScreenshotResult {
                response: PortalResponse::Cancelled,
                uri: None,
            });
        };

        if path == image_out {
            image_file.keep().map_err(|err| AppError::StateIo {
                path: image_out,
                source: err.error,
            })?;
        }

        let uri = encode_file_uri(path_to_bytes(&path))?;
        Ok(ScreenshotResult {
            response: PortalResponse::Success,
            uri: Some(uri),
        })
    }

    /// Handles `org.freedesktop.impl.portal.Screenshot.PickColor`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if script resolution, execution, or color parsing fails.
    pub fn pick_color(
        &self,
        req: &PickColorRequest,
        cancel: &CancelToken,
    ) -> Result<PickColorResult, AppError> {
        let script = resolve_script(&self.config.colorpicker_script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_colorpicker_invocation(
            script.clone(),
            req,
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(PickColorResult {
                response: PortalResponse::Cancelled,
                color: None,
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
        let Some(color) = parse_color_output(&raw)? else {
            return Ok(PickColorResult {
                response: PortalResponse::Cancelled,
                color: None,
            });
        };

        Ok(PickColorResult {
            response: PortalResponse::Success,
            color: Some(color),
        })
    }
}

#[cfg(unix)]
fn path_to_bytes(path: &std::path::Path) -> &[u8] {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes()
}

#[cfg(not(unix))]
fn path_to_bytes(path: &std::path::Path) -> &[u8] {
    path.to_str().map(str::as_bytes).unwrap_or_default()
}

#[cfg(test)]
mod tests;
