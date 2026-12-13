//! Domain rules and script invocation for `org.freedesktop.impl.portal.Account`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};
use crate::uri::encode_file_uri;

/// What `GetUserInformation` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Why the app wants it, to show the user.
    pub reason: String,
}

/// What the user agreed to share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserInformation {
    /// The user id.
    pub id: String,
    /// The user's real name.
    pub name: String,
    /// The avatar's `file://` URI, if any.
    pub image: Option<String>,
}

/// Builds a shell-free [`ScriptInvocation`] for `account.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_account_invocation(
    script: PathBuf,
    req: &AccountRequest,
    out: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }
    let app_id = sanitize_text(&req.app_id);
    let reason = sanitize_text(&req.reason);

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("account"),
        OsString::from("--out"),
        out.as_os_str().to_owned(),
    ];
    push_opt_arg(&mut args, "--reason", &reason);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("account"));
    env.insert("XDP_GIGAS_REASON".into(), OsString::from(reason));
    env.insert("XDP_GIGAS_OUT".into(), out.as_os_str().to_owned());
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

fn invalid(line: &str, reason: &str) -> CoreError {
    CoreError::InvalidScriptOutput {
        what: "account line",
        input: sanitize_text(line),
        reason: reason.into(),
    }
}

/// Parses `account.sh`'s `id=`, `name=` and `image=` lines; `None` when it wrote nothing
/// (the user declined). An image is an absolute path or a `file://` URI; an empty one is
/// no image.
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for another key, a line without `=`, or an image
/// that is neither.
pub fn parse_account_output(raw: &str) -> Result<Option<UserInformation>, CoreError> {
    let mut info = UserInformation::default();
    let mut any = false;
    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        any = true;
        let Some((key, value)) = line.split_once('=') else {
            return Err(invalid(line, "expected `key=value`"));
        };
        let value = value.trim();
        match key.trim() {
            "id" => info.id = sanitize_text(value),
            "name" => info.name = sanitize_text(value),
            "image" if value.is_empty() => info.image = None,
            "image" if value.starts_with("file://") => info.image = Some(sanitize_text(value)),
            "image" if value.starts_with('/') => {
                info.image = Some(encode_file_uri(value.as_bytes())?);
            }
            "image" => {
                return Err(invalid(
                    line,
                    "an image is an absolute path or a file:// URI",
                ));
            }
            _ => return Err(invalid(line, "keys are `id`, `name` and `image`")),
        }
    }
    Ok(any.then_some(info))
}

#[cfg(test)]
mod tests;
