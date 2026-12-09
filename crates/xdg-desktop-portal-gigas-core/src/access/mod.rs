//! Domain rules, script invocation, and decision parsing for `org.freedesktop.impl.portal.Access`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// User decision returned by `access.sh`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessDecision {
    /// Permission granted (`PortalResponse::Success`).
    Granted,
    /// Permission denied or dismissed (`PortalResponse::Cancelled`).
    Denied,
}

/// Request payload for `org.freedesktop.impl.portal.Access.AccessDialog`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Primary dialog title.
    pub title: String,
    /// Secondary subtitle.
    pub subtitle: String,
    /// Body text explaining the requested permission.
    pub body: String,
    /// Optional custom grant button label.
    pub grant_label: Option<String>,
    /// Optional custom deny button label.
    pub deny_label: Option<String>,
    /// Whether the dialog should be modal.
    pub modal: bool,
}

/// Builds a shell-free [`ScriptInvocation`] for `access.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_access_invocation(
    script: PathBuf,
    req: &AccessRequest,
    out_file: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);
    let title = sanitize_text(&req.title);
    let subtitle = sanitize_text(&req.subtitle);
    let body = sanitize_text(&req.body);
    let grant_label = req
        .grant_label
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();
    let deny_label = req
        .deny_label
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("access"),
        OsString::from("--out"),
        out_file.as_os_str().to_os_string(),
    ];
    push_opt_arg(&mut args, "--title", &title);
    push_opt_arg(&mut args, "--subtitle", &subtitle);
    push_opt_arg(&mut args, "--body", &body);
    push_opt_arg(&mut args, "--grant-label", &grant_label);
    push_opt_arg(&mut args, "--deny-label", &deny_label);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("access"));
    env.insert("XDP_GIGAS_OUT".into(), out_file.as_os_str().to_os_string());
    env.insert("XDP_GIGAS_TITLE".into(), OsString::from(title));
    env.insert("XDP_GIGAS_SUBTITLE".into(), OsString::from(subtitle));
    env.insert("XDP_GIGAS_BODY".into(), OsString::from(body));
    env.insert("XDP_GIGAS_GRANT_LABEL".into(), OsString::from(grant_label));
    env.insert("XDP_GIGAS_DENY_LABEL".into(), OsString::from(deny_label));
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Parses the decision written by `access.sh`.
///
/// - `grant`, `allow`, `yes`, `true`, `1` (case-insensitive) → [`AccessDecision::Granted`]
/// - empty, `deny`, `cancel`, `no`, `false`, `0` → [`AccessDecision::Denied`]
///
/// # Errors
///
/// Returns [`CoreError::InvalidOutputLine`] for unrecognized decision tokens.
pub fn parse_access_output(raw: &str) -> Result<AccessDecision, CoreError> {
    let Some((line_no, token)) = raw.lines().enumerate().find_map(|(idx, line)| {
        let trimmed = line.trim_end_matches('\r').trim();
        if trimmed.is_empty() {
            None
        } else {
            Some((idx + 1, trimmed))
        }
    }) else {
        return Ok(AccessDecision::Denied);
    };

    match token.to_ascii_lowercase().as_str() {
        "grant" | "allow" | "yes" | "true" | "1" => Ok(AccessDecision::Granted),
        "deny" | "cancel" | "no" | "false" | "0" => Ok(AccessDecision::Denied),
        _ => Err(CoreError::InvalidOutputLine {
            line: line_no,
            reason: format!("unrecognized access decision '{token}' (expected grant or deny)"),
        }),
    }
}

#[cfg(test)]
mod tests;
