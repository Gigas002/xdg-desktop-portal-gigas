//! Domain rules, script invocation, and output parsing for `org.freedesktop.impl.portal.AppChooser`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// Request payload for `org.freedesktop.impl.portal.AppChooser.ChooseApplication`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppChooserRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Candidate `.desktop` application IDs (without `.desktop` suffix, per XDG spec).
    pub choices: Vec<String>,
    /// Previously selected application ID, if any.
    pub last_choice: Option<String>,
    /// Optional dialog title.
    pub title: Option<String>,
    /// Optional MIME content type being opened.
    pub content_type: Option<String>,
    /// Optional filename being opened.
    pub filename: Option<String>,
    /// Whether the dialog should be modal.
    pub modal: bool,
}

/// Formats candidate app IDs as newline-separated sanitized entries for `XDP_GIGAS_CHOICES_FILE`.
#[must_use]
pub fn format_choices_input(choices: &[String]) -> String {
    let mut out = String::new();
    for choice in choices {
        let clean = sanitize_text(choice);
        if !clean.is_empty() {
            out.push_str(&clean);
            out.push('\n');
        }
    }
    out
}

/// Builds a shell-free [`ScriptInvocation`] for `appchooser.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_appchooser_invocation(
    script: PathBuf,
    req: &AppChooserRequest,
    choices_file: &Path,
    out_file: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);
    let last_choice = req
        .last_choice
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();
    let content_type = req
        .content_type
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();
    let filename = req
        .filename
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();
    let title = req.title.as_deref().map(sanitize_text).unwrap_or_default();

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("appchooser"),
        OsString::from("--choices-file"),
        choices_file.as_os_str().to_os_string(),
        OsString::from("--out"),
        out_file.as_os_str().to_os_string(),
    ];
    push_opt_arg(&mut args, "--last-choice", &last_choice);
    push_opt_arg(&mut args, "--content-type", &content_type);
    push_opt_arg(&mut args, "--filename", &filename);
    push_opt_arg(&mut args, "--title", &title);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("appchooser"));
    env.insert(
        "XDP_GIGAS_CHOICES_FILE".into(),
        choices_file.as_os_str().to_os_string(),
    );
    env.insert("XDP_GIGAS_OUT".into(), out_file.as_os_str().to_os_string());
    env.insert("XDP_GIGAS_LAST_CHOICE".into(), OsString::from(last_choice));
    env.insert(
        "XDP_GIGAS_CONTENT_TYPE".into(),
        OsString::from(content_type),
    );
    env.insert("XDP_GIGAS_FILENAME".into(), OsString::from(filename));
    env.insert("XDP_GIGAS_TITLE".into(), OsString::from(title));
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Parses the chosen application ID written by `appchooser.sh`.
///
/// Empty/whitespace-only output means the user cancelled (`Ok(None)`). Strips a trailing
/// `.desktop` suffix if the script emitted one, matching the XDG portal specification.
///
/// # Errors
///
/// Returns [`CoreError::InvalidOutputLine`] if the output contains NUL bytes or multiple lines.
pub fn parse_appchooser_output(raw: &str) -> Result<Option<String>, CoreError> {
    let mut lines = raw.lines().enumerate().filter_map(|(idx, line)| {
        let trimmed = line.trim_end_matches('\r').trim();
        if trimmed.is_empty() {
            None
        } else {
            Some((idx + 1, trimmed))
        }
    });

    let Some((line_no, first)) = lines.next() else {
        return Ok(None);
    };

    if let Some((extra, _)) = lines.next() {
        return Err(CoreError::InvalidOutputLine {
            line: extra,
            reason: "appchooser script must write at most one application ID".into(),
        });
    }

    if first.contains('\0') {
        return Err(CoreError::InvalidOutputLine {
            line: line_no,
            reason: "application ID contains NUL byte".into(),
        });
    }

    let clean = sanitize_text(first);
    let normalized = clean.strip_suffix(".desktop").unwrap_or(&clean).trim();
    if normalized.is_empty() {
        return Ok(None);
    }

    Ok(Some(normalized.to_string()))
}

#[cfg(test)]
mod tests;
