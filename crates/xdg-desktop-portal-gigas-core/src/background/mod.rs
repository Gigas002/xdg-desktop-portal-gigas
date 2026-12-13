//! Domain rules and script invocation for `org.freedesktop.impl.portal.Background`.
//!
//! One script, three modes: `app-state` lists running apps, `notify` asks whether an app
//! may keep running in the background, `autostart` adds or removes an autostart entry.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// What an app is doing (`GetAppState`'s values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    /// No open window (`0`).
    Background,
    /// At least one open window (`1`).
    Running,
    /// In the foreground (`2`).
    Active,
}

impl AppState {
    /// The spec's value.
    #[must_use]
    pub const fn bits(self) -> u32 {
        match self {
            Self::Background => 0,
            Self::Running => 1,
            Self::Active => 2,
        }
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Background => 0,
            Self::Running => 1,
            Self::Active => 2,
        }
    }
}

/// The user's answer to `NotifyBackground` (`result`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyChoice {
    /// Forbid background activity by this app (`0`).
    Forbid,
    /// Allow background activity by this app (`1`).
    Allow,
    /// Allow this instance only (`2`).
    AllowOnce,
}

impl NotifyChoice {
    /// The spec's value.
    #[must_use]
    pub const fn bits(self) -> u32 {
        match self {
            Self::Forbid => 0,
            Self::Allow => 1,
            Self::AllowOnce => 2,
        }
    }
}

/// What `EnableAutostart` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutostartRequest {
    /// The app.
    pub app_id: String,
    /// Add (`true`) or remove the entry.
    pub enable: bool,
    /// The command line, one argument each.
    pub commandline: Vec<String>,
    /// Start it by D-Bus activation (flag `1`).
    pub dbus_activatable: bool,
}

/// One script run's inputs.
#[derive(Debug, Clone, Copy)]
pub enum BackgroundJob<'a> {
    /// `GetAppState`.
    AppState,
    /// `NotifyBackground` for `app_id`, shown as `name`.
    Notify {
        /// The app.
        app_id: &'a str,
        /// Its display name.
        name: &'a str,
    },
    /// `EnableAutostart`; the command line is in `commandline_file`.
    Autostart {
        /// The request.
        request: &'a AutostartRequest,
        /// The command line, one argument per line (from [`commandline_list`]).
        commandline_file: &'a Path,
    },
}

/// The command line as one argument per line.
///
/// # Errors
///
/// [`CoreError::InvalidSettingValue`] for an argument holding a newline, which no line
/// could carry.
pub fn commandline_list(commandline: &[String]) -> Result<String, CoreError> {
    let mut out = String::new();
    for arg in commandline {
        if arg.contains('\n') || arg.contains('\0') {
            return Err(CoreError::InvalidSettingValue {
                key: "commandline".into(),
                reason: format!("argument {:?} holds a newline or NUL", sanitize_text(arg)),
            });
        }
        out.push_str(arg);
        out.push('\n');
    }
    Ok(out)
}

/// Builds a shell-free [`ScriptInvocation`] for `background.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_background_invocation(
    script: PathBuf,
    job: BackgroundJob<'_>,
    out: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }
    let mode = match job {
        BackgroundJob::AppState => "app-state",
        BackgroundJob::Notify { .. } => "notify",
        BackgroundJob::Autostart { .. } => "autostart",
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
        BackgroundJob::AppState => {}
        BackgroundJob::Notify { app_id, name } => {
            let app_id = sanitize_text(app_id);
            let name = sanitize_text(name);
            push_opt_arg(&mut args, "--app-id", &app_id);
            push_opt_arg(&mut args, "--name", &name);
            env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
            env.insert("XDP_GIGAS_NAME".into(), OsString::from(name));
        }
        BackgroundJob::Autostart {
            request,
            commandline_file,
        } => {
            let app_id = sanitize_text(&request.app_id);
            push_opt_arg(&mut args, "--app-id", &app_id);
            env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
            env.insert("XDP_GIGAS_ENABLE".into(), bool_env(request.enable));
            env.insert(
                "XDP_GIGAS_COMMANDLINE_FILE".into(),
                commandline_file.as_os_str().to_owned(),
            );
            env.insert(
                "XDP_GIGAS_DBUS_ACTIVATABLE".into(),
                bool_env(request.dbus_activatable),
            );
        }
    }
    if debug {
        args.push(OsString::from("--debug"));
    }
    Ok(ScriptInvocation { script, args, env })
}

fn invalid(what: &'static str, line: &str, reason: &str) -> CoreError {
    CoreError::InvalidScriptOutput {
        what,
        input: sanitize_text(line),
        reason: reason.into(),
    }
}

/// Parses `app-state` lines, `<app id> <background|running|active>`. An app listed twice
/// keeps its most active state.
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for a line without a known state.
pub fn parse_app_states(raw: &str) -> Result<BTreeMap<String, AppState>, CoreError> {
    let mut states = BTreeMap::new();
    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (app, state) = line
            .rsplit_once(char::is_whitespace)
            .ok_or_else(|| invalid("app state", line, "expected `<app id> <state>`"))?;
        let state = match state {
            "background" => AppState::Background,
            "running" => AppState::Running,
            "active" => AppState::Active,
            _ => {
                return Err(invalid(
                    "app state",
                    line,
                    "the state is `background`, `running` or `active`",
                ));
            }
        };
        let app = sanitize_text(app.trim());
        let entry = states.entry(app).or_insert(state);
        if state.rank() > entry.rank() {
            *entry = state;
        }
    }
    Ok(states)
}

/// Parses `notify`'s answer: `allow`, `forbid` or `allow-once`; nothing is `allow-once`,
/// which records no lasting decision.
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for anything else.
pub fn parse_notify_choice(raw: &str) -> Result<NotifyChoice, CoreError> {
    match raw.trim() {
        "allow" => Ok(NotifyChoice::Allow),
        "forbid" => Ok(NotifyChoice::Forbid),
        "" | "allow-once" => Ok(NotifyChoice::AllowOnce),
        other => Err(invalid(
            "background choice",
            other,
            "write `allow`, `forbid` or `allow-once`",
        )),
    }
}

#[cfg(test)]
mod tests;
