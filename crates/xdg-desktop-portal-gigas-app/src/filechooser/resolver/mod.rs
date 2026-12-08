//! Locates and validates user-provided chooser scripts without hardcoding any file manager.

use std::fs;
use std::path::{Component, Path, PathBuf};

use xdg_desktop_portal_gigas_core::CoreError;

use crate::error::AppError;

/// Resolves a configured script name or path and verifies it is an executable regular file.
///
/// Bare script names (such as `chooser.sh`) are searched in order across `search_dirs`
/// (typically `~/.config/xdg-desktop-portal-gigas/` and
/// `~/.config/xdg-desktop-portal-gigas/scripts/`). Explicit paths (absolute or containing
/// directory separators) are checked directly.
///
/// # Errors
///
/// Returns:
/// - [`AppError::Core`] with [`CoreError::EmptyScriptCommand`] if `script` is empty.
/// - [`AppError::ScriptNotFound`] if no candidate exists.
/// - [`AppError::ScriptNotRegularFile`] if the target is a directory or special file.
/// - [`AppError::ScriptNotExecutable`] if the file lacks execute permissions.
pub fn resolve_script(script: &Path, search_dirs: &[PathBuf]) -> Result<PathBuf, AppError> {
    if script.as_os_str().is_empty() {
        return Err(AppError::Core(CoreError::EmptyScriptCommand));
    }

    let is_bare_name = !script.is_absolute()
        && script
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .count()
            == 1
        && script.parent().is_none_or(|p| p.as_os_str().is_empty());

    let candidates: Vec<PathBuf> = if is_bare_name {
        search_dirs.iter().map(|dir| dir.join(script)).collect()
    } else {
        vec![script.to_path_buf()]
    };

    for candidate in &candidates {
        if let Ok(meta) = fs::metadata(candidate) {
            if !meta.is_file() {
                return Err(AppError::ScriptNotRegularFile {
                    path: candidate.clone(),
                });
            }
            if !is_executable(&meta) {
                return Err(AppError::ScriptNotExecutable {
                    path: candidate.clone(),
                });
            }
            return Ok(candidate.clone());
        }
    }

    Err(AppError::ScriptNotFound {
        script: script.to_path_buf(),
        searched: candidates,
    })
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &fs::Metadata) -> bool {
    true
}

#[cfg(test)]
mod tests;
