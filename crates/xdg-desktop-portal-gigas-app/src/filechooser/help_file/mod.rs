//! Temporary save-file placeholder with RAII drop cleanup.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use xdg_desktop_portal_gigas_core::filechooser::{
    HELP_FILE_INSTRUCTIONS, MAX_COLLISION_ATTEMPTS, unique_path_in_dir,
};

use crate::error::AppError;

/// Owns a temporary save placeholder file and deletes it on drop unless [`HelpFileGuard::keep`]
/// is called.
#[derive(Debug)]
pub struct HelpFileGuard {
    path: PathBuf,
    keep: bool,
}

impl HelpFileGuard {
    /// Atomically creates a non-colliding placeholder file inside `dir` populated with
    /// [`HELP_FILE_INSTRUCTIONS`].
    ///
    /// Uses `O_CREAT | O_EXCL` (`create_new`) to avoid clobbering existing files even under
    /// concurrent `SaveFile` calls.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Core`] if `dir` is invalid or [`AppError::HelpFile`] if the file
    /// cannot be created or written.
    pub fn create(dir: &Path, filename: &str) -> Result<Self, AppError> {
        let mut tried: Vec<PathBuf> = Vec::new();
        for _ in 0..=MAX_COLLISION_ATTEMPTS {
            let candidate = unique_path_in_dir(dir, filename, |p| {
                tried.iter().any(|t| t == p) || p.exists()
            })?;

            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(mut file) => {
                    if let Err(source) = file
                        .write_all(HELP_FILE_INSTRUCTIONS.as_bytes())
                        .and_then(|()| file.flush())
                    {
                        let _ = fs::remove_file(&candidate);
                        return Err(AppError::HelpFile {
                            path: candidate,
                            source,
                        });
                    }
                    return Ok(Self {
                        path: candidate,
                        keep: false,
                    });
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    tried.push(candidate);
                }
                Err(source) => {
                    return Err(AppError::HelpFile {
                        path: candidate,
                        source,
                    });
                }
            }
        }

        Err(AppError::HelpFile {
            path: dir.join(filename),
            source: io::Error::new(
                io::ErrorKind::AlreadyExists,
                "exhausted collision retries creating save placeholder file",
            ),
        })
    }

    /// Returns the created placeholder file's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Disarms automatic deletion so the placeholder file remains on disk.
    pub fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for HelpFileGuard {
    fn drop(&mut self) {
        if !self.keep
            && let Err(err) = fs::remove_file(&self.path)
            && err.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(
                path = %self.path.display(),
                error = %err,
                "failed to remove temporary save placeholder file"
            );
        }
    }
}

#[cfg(test)]
mod tests;
