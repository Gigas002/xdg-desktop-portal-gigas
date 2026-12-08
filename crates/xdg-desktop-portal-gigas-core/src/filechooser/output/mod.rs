//! Parses newline-separated paths written by a user chooser script.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::error::CoreError;
use crate::filechooser::{ChooserMode, MAX_SELECTED_FILES};

/// Parses raw bytes from the chooser script's output file into validated absolute paths.
///
/// Blank lines are skipped. An empty result means the user cancelled without selecting anything.
///
/// # Errors
///
/// Returns [`CoreError::InvalidOutputLine`] if a path is relative or contains a NUL byte,
/// [`CoreError::TooManyFiles`] if more than [`MAX_SELECTED_FILES`] lines are present, or
/// [`CoreError::InvalidSelection`] if multiple paths are returned for a single-selection request.
pub fn parse_chooser_output(
    bytes: &[u8],
    mode: ChooserMode,
    multiple: bool,
) -> Result<Vec<PathBuf>, CoreError> {
    let mut paths = Vec::new();
    for (idx, raw_line) in bytes.split(|&b| b == b'\n').enumerate() {
        let line_no = idx + 1;
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.is_empty() {
            continue;
        }
        if line.contains(&0) {
            return Err(CoreError::InvalidOutputLine {
                line: line_no,
                reason: "path must not contain NUL bytes".into(),
            });
        }
        if line[0] != b'/' {
            return Err(CoreError::InvalidOutputLine {
                line: line_no,
                reason: "path must be absolute (start with '/')".into(),
            });
        }
        if paths.len() >= MAX_SELECTED_FILES {
            return Err(CoreError::TooManyFiles {
                count: paths.len() + 1,
                max: MAX_SELECTED_FILES,
            });
        }
        paths.push(bytes_to_path_buf(line));
    }

    let allow_multiple = mode == ChooserMode::Open && multiple;
    if !allow_multiple && paths.len() > 1 {
        return Err(CoreError::InvalidSelection {
            reason: format!(
                "expected at most 1 path for {mode} mode, got {}",
                paths.len()
            ),
        });
    }

    Ok(paths)
}

#[cfg(unix)]
fn bytes_to_path_buf(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(bytes.to_vec()))
}

#[cfg(not(unix))]
fn bytes_to_path_buf(bytes: &[u8]) -> PathBuf {
    PathBuf::from(OsString::from(String::from_utf8_lossy(bytes).into_owned()))
}

#[cfg(test)]
mod tests;
