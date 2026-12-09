//! Domain rules and script invocation for `org.freedesktop.impl.portal.Notification`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::str::FromStr;

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// Notification urgency level per XDG Notification portal specification.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NotificationPriority {
    /// Low urgency (`"low"`).
    Low,
    /// Normal urgency (`"normal"`, default).
    #[default]
    Normal,
    /// High urgency (`"high"`).
    High,
    /// Critical/urgent notification (`"urgent"`).
    Urgent,
}

impl NotificationPriority {
    /// Lowercase protocol name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Normal => "normal",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }
}

impl FromStr for NotificationPriority {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "normal" => Ok(Self::Normal),
            "high" => Ok(Self::High),
            "urgent" => Ok(Self::Urgent),
            _ => Err(CoreError::InvalidSettingValue {
                key: "priority".into(),
                reason: format!("unknown priority '{s}' (expected low, normal, high, or urgent)"),
            }),
        }
    }
}

/// Request payload for `org.freedesktop.impl.portal.Notification.AddNotification`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddNotificationRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Application-scoped notification identifier.
    pub id: String,
    /// Notification title / summary.
    pub title: String,
    /// Notification body text.
    pub body: String,
    /// Priority level (`low`, `normal`, `high`, `urgent`).
    pub priority: NotificationPriority,
    /// Optional icon name or path.
    pub icon: Option<String>,
    /// Optional default action identifier.
    pub default_action: Option<String>,
}

/// Request payload for `org.freedesktop.impl.portal.Notification.RemoveNotification`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoveNotificationRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Application-scoped notification identifier to dismiss.
    pub id: String,
}

/// Builds a shell-free [`ScriptInvocation`] for `AddNotification`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_add_invocation(
    script: PathBuf,
    req: &AddNotificationRequest,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);
    let id = sanitize_text(&req.id);
    let title = sanitize_text(&req.title);
    let body = sanitize_text(&req.body);
    let icon = req.icon.as_deref().map(sanitize_text).unwrap_or_default();
    let default_action = req
        .default_action
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("add"),
        OsString::from("--id"),
        OsString::from(&id),
        OsString::from("--priority"),
        OsString::from(req.priority.as_str()),
    ];
    push_opt_arg(&mut args, "--title", &title);
    push_opt_arg(&mut args, "--body", &body);
    push_opt_arg(&mut args, "--icon", &icon);
    push_opt_arg(&mut args, "--default-action", &default_action);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("add"));
    env.insert("XDP_GIGAS_NOTIFICATION_ID".into(), OsString::from(id));
    env.insert("XDP_GIGAS_TITLE".into(), OsString::from(title));
    env.insert("XDP_GIGAS_BODY".into(), OsString::from(body));
    env.insert(
        "XDP_GIGAS_PRIORITY".into(),
        OsString::from(req.priority.as_str()),
    );
    env.insert("XDP_GIGAS_ICON".into(), OsString::from(icon));
    env.insert(
        "XDP_GIGAS_DEFAULT_ACTION".into(),
        OsString::from(default_action),
    );
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Builds a shell-free [`ScriptInvocation`] for `RemoveNotification`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_remove_invocation(
    script: PathBuf,
    req: &RemoveNotificationRequest,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);
    let id = sanitize_text(&req.id);

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("remove"),
        OsString::from("--id"),
        OsString::from(&id),
    ];
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("remove"));
    env.insert("XDP_GIGAS_NOTIFICATION_ID".into(), OsString::from(id));
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

#[cfg(test)]
mod tests;
