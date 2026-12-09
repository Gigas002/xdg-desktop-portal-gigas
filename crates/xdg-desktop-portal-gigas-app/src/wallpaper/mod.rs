//! `Wallpaper` use-case service (`org.freedesktop.impl.portal.Wallpaper`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::wallpaper::{
    WallpaperRequest, build_wallpaper_invocation, is_wallpaper_cancelled, resolve_wallpaper_path,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`WallpaperService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Script filename or path (default `wallpaper.sh`).
    pub script: PathBuf,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the script.
    pub debug: bool,
    /// Extra environment variables passed to the script.
    pub extra_env: BTreeMap<String, String>,
}

/// Result returned by [`WallpaperService::set_wallpaper_uri`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallpaperResult {
    /// Portal response code (`0` success, `1` cancelled, `2` other).
    pub response: PortalResponse,
}

/// Orchestrates `SetWallpaperURI` requests via a user script.
#[derive(Debug, Clone)]
pub struct WallpaperService<R> {
    config: WallpaperConfig,
    runner: R,
}

impl<R> WallpaperService<R> {
    /// Creates a new wallpaper service.
    #[must_use]
    pub const fn new(config: WallpaperConfig, runner: R) -> Self {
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

impl<R: ScriptRunner> WallpaperService<R> {
    /// Handles `org.freedesktop.impl.portal.Wallpaper.SetWallpaperURI`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the URI is invalid, the script is missing, or execution fails.
    pub fn set_wallpaper_uri(
        &self,
        req: &WallpaperRequest,
        cancel: &CancelToken,
    ) -> Result<WallpaperResult, AppError> {
        let path = resolve_wallpaper_path(&req.uri)?;
        let script = resolve_script(&self.config.script, &self.config.script_dirs)?;
        let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
        let invocation = build_wallpaper_invocation(
            script.clone(),
            req,
            &path,
            out_file.path(),
            self.config.debug,
            &self.config.extra_env,
        )?;

        let outcome = self.runner.run(&invocation, cancel)?;
        if outcome.cancelled {
            return Ok(WallpaperResult {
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
        let response = if is_wallpaper_cancelled(&raw) {
            PortalResponse::Cancelled
        } else {
            PortalResponse::Success
        };
        Ok(WallpaperResult { response })
    }
}

#[cfg(test)]
mod tests;
