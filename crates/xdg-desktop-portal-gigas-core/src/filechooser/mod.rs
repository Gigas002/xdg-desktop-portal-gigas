//! Domain model and pure rules for `org.freedesktop.impl.portal.FileChooser`.

pub mod invocation;
pub mod output;
pub mod paths;

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use crate::error::CoreError;

pub use invocation::{ScriptContext, ScriptInvocation};
pub use output::parse_chooser_output;
pub use paths::{
    build_save_files_paths, candidate_start_dirs, resolve_save_target_name, unique_path_in_dir,
};

/// Default fallback filename when a `SaveFile` caller provides no usable name.
pub const DEFAULT_SAVE_FILENAME: &str = "gigas-save.tmp";

/// Maximum number of paths accepted from a chooser output file.
pub const MAX_SELECTED_FILES: usize = 65_536;

/// Maximum number of target filenames accepted in a single `SaveFiles` call.
pub const MAX_SAVE_FILES_COUNT: usize = 4_096;

/// Maximum numeric suffix attempts when avoiding save-file name collisions.
pub const MAX_COLLISION_ATTEMPTS: usize = 10_000;

/// Instructions written into temporary save placeholder files when `create_help_file = true`.
pub const HELP_FILE_INSTRUCTIONS: &str = "\
* xdg-desktop-portal-gigas save instructions *
----------------------------------------------

!!! WARNING !!!
Selecting an existing file will OVERWRITE it!

How to save this file:
1) Move this file to your desired directory.
2) Rename it if needed.
3) Select / open the file in your chooser.

Tips:
- Quit without selecting a file to cancel the save.
----------------------------------------------
";

/// Strategy for picking the starting directory passed to the chooser script.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum StartDirMode {
    /// Prefer the application's suggested folder, falling back to `default_dir`.
    #[default]
    Suggested,
    /// Always start in `default_dir`.
    Default,
    /// Start in the last selected directory (from state), falling back to `default_dir`.
    Last,
}

impl StartDirMode {
    /// Returns the canonical lowercase configuration string for this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Suggested => "suggested",
            Self::Default => "default",
            Self::Last => "last",
        }
    }
}

impl fmt::Display for StartDirMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for StartDirMode {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "suggested" => Ok(Self::Suggested),
            "default" => Ok(Self::Default),
            "last" => Ok(Self::Last),
            _ => Err(CoreError::InvalidSelection {
                reason: format!(
                    "unknown start directory mode '{s}' (expected suggested, default, or last)"
                ),
            }),
        }
    }
}

/// The FileChooser operation being performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChooserMode {
    /// `OpenFile` — choose one or more existing files or directories.
    Open,
    /// `SaveFile` — choose a destination path for saving a single file.
    Save,
    /// `SaveFiles` — choose a destination directory for saving multiple files.
    SaveFiles,
}

impl ChooserMode {
    /// Returns the CLI/environment string representation (`open`, `save`, or `save-files`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Save => "save",
            Self::SaveFiles => "save-files",
        }
    }
}

impl fmt::Display for ChooserMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Domain parameters for `org.freedesktop.impl.portal.FileChooser.OpenFile`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenFileRequest {
    /// Caller application identifier (may be empty for unsandboxed apps).
    pub app_id: String,
    /// Dialog title requested by the caller.
    pub title: String,
    /// Whether multiple files/directories may be selected.
    pub multiple: bool,
    /// Whether the caller wants directories instead of regular files.
    pub directory: bool,
    /// Whether the dialog is modal (advisory).
    pub modal: bool,
    /// Optional suggested starting folder.
    pub current_folder: Option<PathBuf>,
    /// Optional custom label for the accept action.
    pub accept_label: Option<String>,
}

/// Domain parameters for `org.freedesktop.impl.portal.FileChooser.SaveFile`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveFileRequest {
    /// Caller application identifier.
    pub app_id: String,
    /// Dialog title requested by the caller.
    pub title: String,
    /// Whether the dialog is modal (advisory).
    pub modal: bool,
    /// Optional suggested directory to save into.
    pub current_folder: Option<PathBuf>,
    /// Optional suggested filename.
    pub current_name: Option<String>,
    /// Optional full path to an existing file being re-saved.
    pub current_file: Option<PathBuf>,
    /// Optional custom label for the accept action.
    pub accept_label: Option<String>,
}

/// Domain parameters for `org.freedesktop.impl.portal.FileChooser.SaveFiles`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveFilesRequest {
    /// Caller application identifier.
    pub app_id: String,
    /// Dialog title requested by the caller.
    pub title: String,
    /// Whether the dialog is modal (advisory).
    pub modal: bool,
    /// Optional suggested directory to save into.
    pub current_folder: Option<PathBuf>,
    /// Suggested filenames to save inside the chosen directory.
    pub files: Vec<String>,
    /// Optional custom label for the accept action.
    pub accept_label: Option<String>,
}

#[cfg(test)]
mod tests;
