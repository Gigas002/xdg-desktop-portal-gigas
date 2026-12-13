//! Domain rules and script invocation for `org.freedesktop.impl.portal.DynamicLauncher`.
//!
//! One script, two modes: `prepare` confirms a launcher and picks its name, `token` decides
//! whether an app may install launchers without asking. The frontend writes the launcher's
//! `.desktop` file and icon; this backend only answers.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// `SupportedLauncherTypes`: applications and web apps.
pub const SUPPORTED_LAUNCHER_TYPES: u32 = 3;

/// What kind of launcher an app asks for (`launcher_type`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LauncherType {
    /// An application (`1`, the default).
    #[default]
    Application,
    /// A web app (`2`), with a `target` URI.
    Webapp,
}

impl LauncherType {
    /// The type for the spec's value.
    ///
    /// # Errors
    ///
    /// [`CoreError::InvalidSettingValue`] for a value that is not `1` or `2`.
    pub fn from_bits(bits: u32) -> Result<Self, CoreError> {
        match bits {
            1 => Ok(Self::Application),
            2 => Ok(Self::Webapp),
            other => Err(CoreError::InvalidSettingValue {
                key: "launcher_type".into(),
                reason: format!("{other} is not 1 (application) or 2 (webapp)"),
            }),
        }
    }

    /// The name the script sees.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Webapp => "webapp",
        }
    }
}

/// What `PrepareInstall` asks the user to confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherRequest {
    /// The app asking.
    pub app_id: String,
    /// The suggested name.
    pub name: String,
    /// Application or web app.
    pub launcher_type: LauncherType,
    /// A web app's URI.
    pub target: Option<String>,
    /// Whether the user may change the name (default `true`).
    pub editable_name: bool,
}

/// One script run's inputs.
#[derive(Debug, Clone, Copy)]
pub enum LauncherJob<'a> {
    /// `PrepareInstall`; the icon's bytes are in `icon_file` when it is an image.
    Prepare {
        /// The request.
        request: &'a LauncherRequest,
        /// The icon's bytes.
        icon_file: Option<&'a Path>,
    },
    /// `RequestInstallToken` for `app_id`.
    Token {
        /// The app asking.
        app_id: &'a str,
    },
}

/// Builds a shell-free [`ScriptInvocation`] for `dynamiclauncher.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_dynamiclauncher_invocation(
    script: PathBuf,
    job: LauncherJob<'_>,
    out: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }
    let mode = match job {
        LauncherJob::Prepare { .. } => "prepare",
        LauncherJob::Token { .. } => "token",
    };
    let mut args = vec![
        OsString::from("--mode"),
        OsString::from(mode),
        OsString::from("--out"),
        out.as_os_str().to_owned(),
    ];
    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from(mode));
    env.insert("XDP_GIGAS_OUT".into(), out.as_os_str().to_owned());
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));
    match job {
        LauncherJob::Prepare { request, icon_file } => {
            let app_id = sanitize_text(&request.app_id);
            let name = sanitize_text(&request.name);
            push_opt_arg(&mut args, "--app-id", &app_id);
            push_opt_arg(&mut args, "--name", &name);
            env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
            env.insert("XDP_GIGAS_NAME".into(), OsString::from(name));
            env.insert(
                "XDP_GIGAS_LAUNCHER_TYPE".into(),
                OsString::from(request.launcher_type.as_str()),
            );
            env.insert(
                "XDP_GIGAS_TARGET".into(),
                OsString::from(sanitize_text(request.target.as_deref().unwrap_or(""))),
            );
            env.insert(
                "XDP_GIGAS_EDITABLE_NAME".into(),
                bool_env(request.editable_name),
            );
            if let Some(icon) = icon_file {
                env.insert("XDP_GIGAS_ICON_FILE".into(), icon.as_os_str().to_owned());
            }
        }
        LauncherJob::Token { app_id } => {
            let app_id = sanitize_text(app_id);
            push_opt_arg(&mut args, "--app-id", &app_id);
            env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
        }
    }
    if debug {
        args.push(OsString::from("--debug"));
    }
    Ok(ScriptInvocation { script, args, env })
}

/// The launcher's name from `prepare`'s output: its first line, trimmed. `None` (nothing
/// written) is a cancel; a name the request doesn't let the user edit stays the suggested
/// one.
#[must_use]
pub fn parse_prepare_output(raw: &str, request: &LauncherRequest) -> Option<String> {
    let name = sanitize_text(raw.lines().next().unwrap_or("").trim());
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some(if request.editable_name {
        name.to_owned()
    } else {
        request.name.clone()
    })
}

/// Whether `token`'s output grants the token: exactly `allow`; anything else denies.
#[must_use]
pub fn parse_token_output(raw: &str) -> bool {
    raw.trim() == "allow"
}

#[cfg(test)]
mod tests;
