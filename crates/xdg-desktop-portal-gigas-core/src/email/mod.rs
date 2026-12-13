//! Domain rules and script invocation for `org.freedesktop.impl.portal.Email`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};
use crate::uri::decode_file_uri;

/// Longest body passed on, in bytes; the rest is cut at a character boundary.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// What `ComposeEmail` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmailRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Recipients (`address` and `addresses`).
    pub to: Vec<String>,
    /// Carbon-copy recipients.
    pub cc: Vec<String>,
    /// Blind carbon-copy recipients.
    pub bcc: Vec<String>,
    /// Subject line.
    pub subject: String,
    /// Body text.
    pub body: String,
    /// `file://` URIs of the files to attach.
    pub attachments: Vec<String>,
}

/// The files `email.sh` reads its long inputs from, made by the caller.
#[derive(Debug, Clone, Copy)]
pub struct EmailFiles<'a> {
    /// Where the script writes `cancel` to cancel.
    pub out: &'a Path,
    /// The body, from [`email_body`].
    pub body: &'a Path,
    /// The attachments, from [`attachment_list`].
    pub attachments: &'a Path,
}

/// What the script decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailDecision {
    /// The mail was handed to the mail client (empty output).
    Composed,
    /// The user cancelled (`cancel`).
    Cancelled,
}

/// The body as the script reads it: control characters other than newlines and tabs
/// removed, at most [`MAX_BODY_BYTES`].
#[must_use]
pub fn email_body(body: &str) -> String {
    let mut out = String::with_capacity(body.len().min(MAX_BODY_BYTES));
    for ch in body.chars() {
        if ch.is_control() && ch != '\n' && ch != '\t' {
            continue;
        }
        if out.len() + ch.len_utf8() > MAX_BODY_BYTES {
            break;
        }
        out.push(ch);
    }
    out
}

/// The attachments as newline-separated absolute paths.
///
/// # Errors
///
/// [`CoreError::InvalidUri`] for an attachment that isn't a local `file://` URI, and
/// [`CoreError::InvalidPath`] for a path with a newline, which the list can't hold.
pub fn attachment_list(uris: &[String]) -> Result<Vec<u8>, CoreError> {
    let mut out = Vec::new();
    for uri in uris {
        let path = decode_file_uri(uri)?;
        if path.contains(&b'\n') {
            return Err(CoreError::InvalidPath {
                path: sanitize_text(&String::from_utf8_lossy(&path)),
                reason: "an attachment path must not contain a newline".into(),
            });
        }
        out.extend_from_slice(&path);
        out.push(b'\n');
    }
    Ok(out)
}

fn address_list(addresses: &[String]) -> String {
    addresses
        .iter()
        .map(|a| sanitize_text(a.trim()))
        .filter(|a| !a.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Builds a shell-free [`ScriptInvocation`] for `email.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_email_invocation(
    script: PathBuf,
    req: &EmailRequest,
    files: EmailFiles<'_>,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }
    let app_id = sanitize_text(&req.app_id);
    let subject = sanitize_text(&req.subject);
    let to = address_list(&req.to);

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("email"),
        OsString::from("--out"),
        files.out.as_os_str().to_owned(),
    ];
    push_opt_arg(&mut args, "--subject", &subject);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("email"));
    env.insert("XDP_GIGAS_TO".into(), OsString::from(to));
    env.insert("XDP_GIGAS_CC".into(), OsString::from(address_list(&req.cc)));
    env.insert(
        "XDP_GIGAS_BCC".into(),
        OsString::from(address_list(&req.bcc)),
    );
    env.insert("XDP_GIGAS_SUBJECT".into(), OsString::from(subject));
    env.insert(
        "XDP_GIGAS_BODY_FILE".into(),
        files.body.as_os_str().to_owned(),
    );
    env.insert(
        "XDP_GIGAS_ATTACHMENTS_FILE".into(),
        files.attachments.as_os_str().to_owned(),
    );
    env.insert("XDP_GIGAS_OUT".into(), files.out.as_os_str().to_owned());
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Parses `email.sh`'s output: empty when composed, `cancel` when cancelled.
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for anything else.
pub fn parse_email_output(raw: &str) -> Result<EmailDecision, CoreError> {
    match raw.trim() {
        "" => Ok(EmailDecision::Composed),
        "cancel" => Ok(EmailDecision::Cancelled),
        other => Err(CoreError::InvalidScriptOutput {
            what: "email decision",
            input: sanitize_text(other),
            reason: "write nothing, or `cancel`".into(),
        }),
    }
}

#[cfg(test)]
mod tests;
