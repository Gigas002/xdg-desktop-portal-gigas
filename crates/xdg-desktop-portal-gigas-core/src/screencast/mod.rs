//! Domain rules and script invocation for `org.freedesktop.impl.portal.ScreenCast`.
//!
//! One script run serves a session: at `Start` it picks a source (or reuses the restore
//! text it wrote before), writes `<monitor|window> <restore text>` to its output file, then
//! streams; the first line on its stdout is the PipeWire node id.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// `restore_data` vendor: the frontend hands back only data with this vendor.
pub const RESTORE_VENDOR: &str = "xdg-desktop-portal-gigas";

/// `restore_data` version of the data this backend writes.
pub const RESTORE_VERSION: u32 = 1;

/// Bitmask of ScreenCast source types (`types` option, `AvailableSourceTypes`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SourceTypes(u32);

impl SourceTypes {
    /// A monitor (`1`); a region of one is streamed as a monitor.
    pub const MONITOR: u32 = 1;
    /// A window (`2`).
    pub const WINDOW: u32 = 2;
    /// A virtual monitor (`4`): not offered.
    pub const VIRTUAL: u32 = 4;

    /// The types this backend offers: monitors and windows.
    pub const AVAILABLE: Self = Self(Self::MONITOR | Self::WINDOW);

    /// Keeps the offered types of `bits`; none of them means monitors (the spec's default).
    #[must_use]
    pub const fn requested(bits: u32) -> Self {
        let offered = bits & Self::AVAILABLE.0;
        if offered == 0 {
            Self(Self::MONITOR)
        } else {
            Self(offered)
        }
    }

    /// The raw bitmask.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// The set types as a comma-separated list (`monitor,window`).
    #[must_use]
    pub fn as_csv(self) -> String {
        let mut names = Vec::new();
        if self.0 & Self::MONITOR != 0 {
            names.push("monitor");
        }
        if self.0 & Self::WINDOW != 0 {
            names.push("window");
        }
        names.join(",")
    }
}

/// How the cursor appears in the stream (`cursor_mode` option, `AvailableCursorModes`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CursorMode {
    /// Not in the frames (`1`), the spec's default.
    #[default]
    Hidden,
    /// Painted into the frames (`2`).
    Embedded,
}

impl CursorMode {
    /// The modes this backend offers: hidden and embedded (no cursor metadata).
    pub const AVAILABLE: u32 = 1 | 2;

    /// The mode for a requested `cursor_mode`: metadata (`4`) falls back to embedded, so
    /// the cursor still shows; anything else unknown to hidden.
    #[must_use]
    pub const fn requested(bits: u32) -> Self {
        if bits & (2 | 4) != 0 {
            Self::Embedded
        } else {
            Self::Hidden
        }
    }

    /// The name scripts get (`hidden`, `embedded`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Embedded => "embedded",
        }
    }
}

/// What a session's `SelectSources` asked for, used at `Start`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenCastRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// The source types the app accepts.
    pub types: SourceTypes,
    /// The cursor mode.
    pub cursor: CursorMode,
    /// `persist_mode`: `0` don't keep, `1` while the app runs, `2` until revoked.
    pub persist_mode: u32,
    /// The restore text the script wrote last time, when the app asks to restore.
    pub restore: Option<String>,
}

/// The kind of source a script picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceType {
    /// A monitor or a region of one.
    Monitor,
    /// A window.
    Window,
}

impl SourceType {
    /// The spec's value (`1` monitor, `2` window).
    #[must_use]
    pub const fn bits(self) -> u32 {
        match self {
            Self::Monitor => SourceTypes::MONITOR,
            Self::Window => SourceTypes::WINDOW,
        }
    }
}

/// What the script picked: the source's type and the text that restores the choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The source's type.
    pub source_type: SourceType,
    /// Opaque to the daemon; given back as `XDP_GIGAS_RESTORE` (empty: nothing to restore).
    pub restore: String,
}

/// Builds a shell-free [`ScriptInvocation`] for `screencast.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_screencast_invocation(
    script: PathBuf,
    req: &ScreenCastRequest,
    out: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);
    let restore = req
        .restore
        .as_deref()
        .map(sanitize_text)
        .unwrap_or_default();
    let types = req.types.as_csv();
    let persist = req.persist_mode.min(2).to_string();

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("screencast"),
        OsString::from("--types"),
        OsString::from(&types),
        OsString::from("--cursor"),
        OsString::from(req.cursor.name()),
        OsString::from("--persist"),
        OsString::from(&persist),
        OsString::from("--out"),
        out.as_os_str().to_owned(),
    ];
    push_opt_arg(&mut args, "--restore", &restore);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("screencast"));
    env.insert("XDP_GIGAS_TYPES".into(), OsString::from(types));
    env.insert("XDP_GIGAS_CURSOR".into(), OsString::from(req.cursor.name()));
    env.insert("XDP_GIGAS_PERSIST".into(), OsString::from(persist));
    env.insert("XDP_GIGAS_RESTORE".into(), OsString::from(restore));
    env.insert("XDP_GIGAS_OUT".into(), out.as_os_str().to_owned());
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Parses the script's first stdout line: the PipeWire node id.
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] when the line isn't a positive integer.
pub fn parse_node_id(line: &str) -> Result<u32, CoreError> {
    let trimmed = line.trim();
    match trimmed.parse::<u32>() {
        Ok(id) if id > 0 => Ok(id),
        _ => Err(CoreError::InvalidScriptOutput {
            what: "PipeWire node id",
            input: sanitize_text(trimmed),
            reason: "the first stdout line must be a positive integer".into(),
        }),
    }
}

/// Parses what the script wrote to its output file: `<monitor|window> <restore text>` on
/// the first non-empty line. `None` when it wrote nothing.
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for a type other than `monitor` or `window`, or one
/// the app didn't accept.
pub fn parse_selection(raw: &str, accepted: SourceTypes) -> Result<Option<Selection>, CoreError> {
    let Some(line) = raw.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return Ok(None);
    };
    let (kind, restore) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let source_type = match kind {
        "monitor" => SourceType::Monitor,
        "window" => SourceType::Window,
        _ => {
            return Err(CoreError::InvalidScriptOutput {
                what: "screencast selection",
                input: sanitize_text(line),
                reason: "it must start with `monitor` or `window`".into(),
            });
        }
    };
    if accepted.bits() & source_type.bits() == 0 {
        return Err(CoreError::InvalidScriptOutput {
            what: "screencast selection",
            input: sanitize_text(line),
            reason: format!("the app accepts only {}", accepted.as_csv()),
        });
    }
    Ok(Some(Selection {
        source_type,
        restore: sanitize_text(restore.trim()),
    }))
}

#[cfg(test)]
mod tests;
