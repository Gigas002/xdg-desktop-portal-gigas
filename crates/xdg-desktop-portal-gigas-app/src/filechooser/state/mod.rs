//! Atomic persistence for the last selected directory (`last_dir`).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

use crate::error::AppError;

const LAST_DIR_FILE: &str = "last_dir";
const MAX_LAST_DIR_BYTES: usize = 64 * 1024;

/// Stores FileChooser runtime state (such as `last_dir`) inside a given state directory.
#[derive(Debug, Clone)]
pub struct StateStore {
    state_dir: PathBuf,
}

impl StateStore {
    /// Creates a new [`StateStore`] rooted at `state_dir`.
    #[must_use]
    pub fn new(state_dir: PathBuf) -> Self {
        Self { state_dir }
    }

    /// Reads the last saved directory, returning `Ok(None)` if no state exists yet or the stored
    /// path is empty/relative.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::StateIo`] if the state file exists but cannot be read.
    pub fn read_last_dir(&self) -> Result<Option<PathBuf>, AppError> {
        let path = self.state_dir.join(LAST_DIR_FILE);
        let file = match File::open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(AppError::StateIo { path, source }),
        };

        let mut bytes = Vec::new();
        file.take((MAX_LAST_DIR_BYTES as u64).saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|source| AppError::StateIo {
                path: path.clone(),
                source,
            })?;
        if bytes.len() > MAX_LAST_DIR_BYTES {
            tracing::warn!(
                path = %path.display(),
                max_bytes = MAX_LAST_DIR_BYTES,
                "ignoring oversized last_dir state file"
            );
            return Ok(None);
        }

        let mut slice = bytes.as_slice();
        while let Some(&last) = slice.last() {
            if last == b'\n' || last == b'\r' {
                slice = &slice[..slice.len() - 1];
            } else {
                break;
            }
        }
        if slice.is_empty() || slice.contains(&0) || slice[0] != b'/' {
            tracing::warn!(path = %path.display(), "ignoring invalid last_dir state entry");
            return Ok(None);
        }

        Ok(Some(bytes_to_path_buf(slice)))
    }

    /// Atomically writes `dir` to `last_dir` using a temporary file in the same directory and
    /// rename.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::StateIo`] if creating the state directory or writing/renaming the file
    /// fails.
    pub fn write_last_dir(&self, dir: &Path) -> Result<(), AppError> {
        fs::create_dir_all(&self.state_dir).map_err(|source| AppError::StateIo {
            path: self.state_dir.clone(),
            source,
        })?;

        let target = self.state_dir.join(LAST_DIR_FILE);
        let mut tmp =
            NamedTempFile::new_in(&self.state_dir).map_err(|source| AppError::StateIo {
                path: self.state_dir.clone(),
                source,
            })?;

        tmp.write_all(path_to_bytes(dir))
            .and_then(|()| tmp.write_all(b"\n"))
            .and_then(|()| tmp.flush())
            .map_err(|source| AppError::StateIo {
                path: target.clone(),
                source,
            })?;

        tmp.persist(&target).map_err(|err| AppError::StateIo {
            path: target,
            source: err.error,
        })?;

        Ok(())
    }

    /// Updates `last_dir` from a selected path (directory directly, or parent directory of a
    /// file). IO failures are logged as warnings without failing the portal call.
    pub fn record_selection(&self, selected: &Path) {
        let dir = if selected.is_dir() {
            Some(selected)
        } else {
            selected.parent()
        };

        let Some(dir) = dir.filter(|p| p.is_absolute()) else {
            return;
        };

        if let Err(err) = self.write_last_dir(dir) {
            tracing::warn!(error = %err, dir = %dir.display(), "failed to persist last_dir");
        }
    }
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

#[cfg(unix)]
fn bytes_to_path_buf(bytes: &[u8]) -> PathBuf {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(bytes.to_vec()))
}

#[cfg(not(unix))]
fn bytes_to_path_buf(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests;
