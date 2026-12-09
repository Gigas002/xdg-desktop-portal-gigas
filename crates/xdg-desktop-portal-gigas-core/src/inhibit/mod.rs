//! Domain flags and script invocation for `org.freedesktop.impl.portal.Inhibit`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// Bitmask of XDG Inhibit portal flags (`org.freedesktop.impl.portal.Inhibit.Inhibit`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct InhibitFlags(u32);

impl InhibitFlags {
    /// Inhibit session logout (`1`).
    pub const LOGOUT: u32 = 1;
    /// Inhibit user switching (`2`).
    pub const USER_SWITCH: u32 = 2;
    /// Inhibit system suspend (`4`).
    pub const SUSPEND: u32 = 4;
    /// Inhibit session idle / screen lock (`8`).
    pub const IDLE: u32 = 8;

    /// Wraps a raw XDG inhibit bitmask (retaining only known bits `0x0F`).
    #[must_use]
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & (Self::LOGOUT | Self::USER_SWITCH | Self::SUSPEND | Self::IDLE))
    }

    /// Returns the raw bitmask value.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` when no known flags are set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns lowercase names for every set flag in canonical order.
    #[must_use]
    pub fn names(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.0 & Self::LOGOUT != 0 {
            out.push("logout");
        }
        if self.0 & Self::USER_SWITCH != 0 {
            out.push("user-switch");
        }
        if self.0 & Self::SUSPEND != 0 {
            out.push("suspend");
        }
        if self.0 & Self::IDLE != 0 {
            out.push("idle");
        }
        out
    }

    /// Formats set flags as a comma-separated list (e.g. `"suspend,idle"`).
    #[must_use]
    pub fn as_csv(self) -> String {
        self.names().join(",")
    }
}

/// Request payload for `org.freedesktop.impl.portal.Inhibit.Inhibit`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InhibitRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Requested inhibit bitmask.
    pub flags: InhibitFlags,
    /// Optional human-readable reason string.
    pub reason: Option<String>,
}

/// Builds a shell-free [`ScriptInvocation`] for `inhibit.sh`.
///
/// The script should hold the requested inhibition (for example via `exec systemd-inhibit ... sleep
/// infinity`) until terminated by `Request.Close`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_inhibit_invocation(
    script: PathBuf,
    req: &InhibitRequest,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);
    let reason = req.reason.as_deref().map(sanitize_text).unwrap_or_default();
    let flags_csv = req.flags.as_csv();

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("inhibit"),
        OsString::from("--flags"),
        OsString::from(&flags_csv),
    ];
    push_opt_arg(&mut args, "--reason", &reason);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("inhibit"));
    env.insert("XDP_GIGAS_FLAGS".into(), OsString::from(flags_csv));
    env.insert(
        "XDP_GIGAS_FLAGS_BITS".into(),
        OsString::from(req.flags.bits().to_string()),
    );
    env.insert("XDP_GIGAS_REASON".into(), OsString::from(reason));
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

#[cfg(test)]
mod tests;
