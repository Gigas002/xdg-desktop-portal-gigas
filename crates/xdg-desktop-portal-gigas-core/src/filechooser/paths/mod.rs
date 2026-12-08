//! Pure path-resolution and save-filename safety rules for `FileChooser`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::filechooser::{
    DEFAULT_SAVE_FILENAME, MAX_COLLISION_ATTEMPTS, MAX_SAVE_FILES_COUNT, StartDirMode,
};
use crate::portal::sanitize_text;

/// Returns candidate starting directories in preference order according to `mode`.
///
/// The caller checks filesystem existence and picks the first existing directory.
#[must_use]
pub fn candidate_start_dirs(
    mode: StartDirMode,
    suggested: Option<&Path>,
    last_dir: Option<&Path>,
    default_dir: &Path,
) -> Vec<PathBuf> {
    let mut candidates = Vec::with_capacity(2);
    match mode {
        StartDirMode::Suggested => {
            if let Some(dir) = suggested.filter(|p| p.is_absolute()) {
                candidates.push(dir.to_path_buf());
            }
        }
        StartDirMode::Default => {}
        StartDirMode::Last => {
            if let Some(dir) = last_dir.filter(|p| p.is_absolute()) {
                candidates.push(dir.to_path_buf());
            }
        }
    }
    if candidates.last().map(PathBuf::as_path) != Some(default_dir) {
        candidates.push(default_dir.to_path_buf());
    }
    candidates
}

/// Resolves a safe single-component filename for `SaveFile`.
///
/// Prefers the basename of `current_file` (when re-saving an existing file), then `current_name`,
/// stripping any directory components or traversal segments and falling back to
/// [`DEFAULT_SAVE_FILENAME`].
#[must_use]
pub fn resolve_save_target_name(current_file: Option<&Path>, current_name: Option<&str>) -> String {
    if let Some(file) = current_file
        && let Some(name) = file.file_name().and_then(|n| n.to_str())
        && let Some(clean) = sanitize_filename(name)
    {
        return clean;
    }

    if let Some(name) = current_name
        && let Some(clean) = sanitize_filename(name)
    {
        return clean;
    }

    DEFAULT_SAVE_FILENAME.to_string()
}

/// Finds a non-colliding path inside `dir` for `filename` using `exists` to test collisions.
///
/// Appends `_1`, `_2`, ... before the extension when needed, up to [`MAX_COLLISION_ATTEMPTS`].
///
/// # Errors
///
/// Returns [`CoreError::InvalidPath`] if `dir` is not absolute or all collision attempts are
/// exhausted.
pub fn unique_path_in_dir<F>(
    dir: &Path,
    filename: &str,
    mut exists: F,
) -> Result<PathBuf, CoreError>
where
    F: FnMut(&Path) -> bool,
{
    if !dir.is_absolute() {
        return Err(CoreError::InvalidPath {
            path: dir.display().to_string(),
            reason: "target directory must be absolute".into(),
        });
    }

    let safe_name = sanitize_filename(filename).unwrap_or_else(|| DEFAULT_SAVE_FILENAME.into());
    let first = dir.join(&safe_name);
    if !exists(&first) {
        return Ok(first);
    }

    let (stem, ext) = split_stem_and_ext(&safe_name);
    for idx in 1..=MAX_COLLISION_ATTEMPTS {
        let candidate_name = if ext.is_empty() {
            format!("{stem}_{idx}")
        } else {
            format!("{stem}_{idx}{ext}")
        };
        let candidate = dir.join(candidate_name);
        if !exists(&candidate) {
            return Ok(candidate);
        }
    }

    Err(CoreError::InvalidPath {
        path: first.display().to_string(),
        reason: format!("could not find unique filename after {MAX_COLLISION_ATTEMPTS} attempts"),
    })
}

/// Builds safe, non-colliding destination paths inside `target_dir` for `SaveFiles`.
///
/// Every requested filename is sanitized to a single path component so traversal attempts
/// (`../secret`) can never escape `target_dir`.
///
/// # Errors
///
/// Returns [`CoreError::InvalidPath`] if `target_dir` is relative, or
/// [`CoreError::TooManyFiles`] if `filenames` exceeds [`MAX_SAVE_FILES_COUNT`].
pub fn build_save_files_paths<F>(
    target_dir: &Path,
    filenames: &[String],
    mut exists: F,
) -> Result<Vec<PathBuf>, CoreError>
where
    F: FnMut(&Path) -> bool,
{
    if !target_dir.is_absolute() {
        return Err(CoreError::InvalidPath {
            path: target_dir.display().to_string(),
            reason: "target directory must be absolute".into(),
        });
    }
    if filenames.len() > MAX_SAVE_FILES_COUNT {
        return Err(CoreError::TooManyFiles {
            count: filenames.len(),
            max: MAX_SAVE_FILES_COUNT,
        });
    }

    let mut reserved: HashSet<PathBuf> = HashSet::with_capacity(filenames.len());
    let mut result = Vec::with_capacity(filenames.len());
    for raw_name in filenames {
        let chosen =
            unique_path_in_dir(target_dir, raw_name, |p| reserved.contains(p) || exists(p))?;
        reserved.insert(chosen.clone());
        result.push(chosen);
    }
    Ok(result)
}

const MAX_FILENAME_BYTES: usize = 200;
const MAX_PRESERVED_EXT_BYTES: usize = 32;

fn sanitize_filename(raw: &str) -> Option<String> {
    // Take only the last component after any '/' or '\' so traversal cannot escape target dir.
    let base = raw.rsplit(['/', '\\']).next()?;
    let cleaned = sanitize_text(base);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return None;
    }

    if trimmed.len() <= MAX_FILENAME_BYTES {
        return Some(trimmed.to_string());
    }

    // Truncate cleanly on a UTF-8 char boundary while preserving a short file extension so
    // collision suffixes (_10000) still stay well under Linux NAME_MAX (255 bytes).
    let (stem, ext) = split_stem_and_ext(trimmed);
    let kept_ext = if ext.len() <= MAX_PRESERVED_EXT_BYTES {
        ext
    } else {
        ""
    };
    let stem_budget = MAX_FILENAME_BYTES.saturating_sub(kept_ext.len());
    let mut end = stem.len().min(stem_budget);
    while end > 0 && !stem.is_char_boundary(end) {
        end -= 1;
    }
    let truncated_stem = stem[..end].trim_end();
    if truncated_stem.is_empty() {
        return None;
    }
    Some(format!("{truncated_stem}{kept_ext}"))
}

fn split_stem_and_ext(filename: &str) -> (&str, &str) {
    match filename.rfind('.') {
        // Keep leading dotfiles like `.bashrc` intact as stem with empty extension.
        Some(idx) if idx > 0 => (&filename[..idx], &filename[idx..]),
        _ => (filename, ""),
    }
}

#[cfg(test)]
mod tests;
