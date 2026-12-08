//! Builds the clean CLI-flag and `XDP_GIGAS_*` environment contract for user chooser scripts.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::filechooser::ChooserMode;
use crate::portal::sanitize_text;

/// Input context describing a single file chooser invocation.
#[derive(Debug, Clone, Copy)]
pub struct ScriptContext<'a> {
    /// Operation mode (`open`, `save`, or `save-files`).
    pub mode: ChooserMode,
    /// Whether multiple selections are allowed.
    pub multiple: bool,
    /// Whether the user is picking a directory.
    pub directory: bool,
    /// Starting directory (for `open` / `save-files`) or suggested target path (for `save`).
    pub path: &'a Path,
    /// Temporary output file path where the script writes newline-separated selected paths.
    pub out_file: &'a Path,
    /// Dialog title from the requesting application.
    pub title: &'a str,
    /// Application identifier from the requesting application.
    pub app_id: &'a str,
    /// Suggested target filename (populated for `save`).
    pub current_name: Option<&'a str>,
    /// Optional custom accept-button label.
    pub accept_label: Option<&'a str>,
    /// Whether debug logging is active.
    pub debug: bool,
}

/// Complete, shell-free process invocation for a user chooser script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptInvocation {
    /// Executable script path.
    pub script: PathBuf,
    /// Explicit CLI arguments passed directly via `execve` (never through a shell).
    pub args: Vec<OsString>,
    /// Environment variables passed to the script (`extra_env` plus `XDP_GIGAS_*`).
    pub env: BTreeMap<String, OsString>,
}

impl ScriptInvocation {
    /// Constructs a [`ScriptInvocation`] from the resolved script path, dialog context, and
    /// user-configured extra environment variables.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
    pub fn build(
        script: PathBuf,
        ctx: &ScriptContext<'_>,
        extra_env: &BTreeMap<String, String>,
    ) -> Result<Self, CoreError> {
        if script.as_os_str().is_empty() {
            return Err(CoreError::EmptyScriptCommand);
        }

        let is_save = ctx.mode == ChooserMode::Save;
        let is_directory = ctx.directory || ctx.mode == ChooserMode::SaveFiles;
        let title = sanitize_text(ctx.title);
        let app_id = sanitize_text(ctx.app_id);
        let current_name = ctx.current_name.map(sanitize_text).unwrap_or_default();
        let accept_label = ctx.accept_label.map(sanitize_text).unwrap_or_default();

        let mut args = vec![
            OsString::from("--mode"),
            OsString::from(ctx.mode.as_str()),
            OsString::from("--path"),
            ctx.path.as_os_str().to_os_string(),
            OsString::from("--out"),
            ctx.out_file.as_os_str().to_os_string(),
        ];

        if ctx.multiple {
            args.push(OsString::from("--multiple"));
        }
        if is_directory {
            args.push(OsString::from("--directory"));
        }
        if is_save {
            args.push(OsString::from("--save"));
        }
        if !title.is_empty() {
            args.push(OsString::from("--title"));
            args.push(OsString::from(&title));
        }
        if !app_id.is_empty() {
            args.push(OsString::from("--app-id"));
            args.push(OsString::from(&app_id));
        }
        if ctx.debug {
            args.push(OsString::from("--debug"));
        }

        // Start from user-configured env vars, then apply contract variables so callers always see
        // accurate XDP_GIGAS_* values.
        let mut env: BTreeMap<String, OsString> = extra_env
            .iter()
            .map(|(k, v)| (k.clone(), OsString::from(v)))
            .collect();

        env.insert("XDP_GIGAS_MODE".into(), OsString::from(ctx.mode.as_str()));
        env.insert("XDP_GIGAS_MULTIPLE".into(), bool_env(ctx.multiple));
        env.insert("XDP_GIGAS_DIRECTORY".into(), bool_env(is_directory));
        env.insert("XDP_GIGAS_SAVE".into(), bool_env(is_save));
        env.insert("XDP_GIGAS_PATH".into(), ctx.path.as_os_str().to_os_string());
        env.insert(
            "XDP_GIGAS_OUT".into(),
            ctx.out_file.as_os_str().to_os_string(),
        );
        env.insert("XDP_GIGAS_TITLE".into(), OsString::from(title));
        env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
        env.insert(
            "XDP_GIGAS_CURRENT_NAME".into(),
            OsString::from(current_name),
        );
        env.insert(
            "XDP_GIGAS_ACCEPT_LABEL".into(),
            OsString::from(accept_label),
        );
        env.insert("XDP_GIGAS_DEBUG".into(), bool_env(ctx.debug));

        Ok(Self { script, args, env })
    }
}

fn bool_env(flag: bool) -> OsString {
    OsString::from(if flag { "1" } else { "0" })
}

#[cfg(test)]
mod tests;
