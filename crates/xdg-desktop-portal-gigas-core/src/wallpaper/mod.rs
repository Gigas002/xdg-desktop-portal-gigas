//! Domain rules, URI decoding, and script invocation for `org.freedesktop.impl.portal.Wallpaper`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};
use crate::uri::decode_file_uri;

/// Which surface(s) a wallpaper change targets (`set-on` option in XDG Wallpaper portal).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WallpaperTarget {
    /// Desktop background only (`"background"`).
    #[default]
    Background,
    /// Lock screen only (`"lockscreen"`).
    Lockscreen,
    /// Both desktop background and lock screen (`"both"`).
    Both,
}

impl WallpaperTarget {
    /// Lowercase protocol name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Lockscreen => "lockscreen",
            Self::Both => "both",
        }
    }
}

impl FromStr for WallpaperTarget {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "background" => Ok(Self::Background),
            "lockscreen" => Ok(Self::Lockscreen),
            "both" => Ok(Self::Both),
            _ => Err(CoreError::InvalidSettingValue {
                key: "set-on".into(),
                reason: format!(
                    "unknown wallpaper target '{s}' (expected background, lockscreen, or both)"
                ),
            }),
        }
    }
}

/// Request payload for `org.freedesktop.impl.portal.Wallpaper.SetWallpaperURI`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallpaperRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Wallpaper `file://` URI.
    pub uri: String,
    /// Whether the user asked for a preview confirmation before applying.
    pub show_preview: bool,
    /// Target surface (`background`, `lockscreen`, or `both`).
    pub set_on: WallpaperTarget,
}

/// Decodes and validates a `file://` wallpaper URI into an absolute local path.
///
/// # Errors
///
/// Returns [`CoreError::InvalidUri`] or [`CoreError::InvalidPath`] if `uri` is not a valid local
/// absolute `file://` URI.
pub fn resolve_wallpaper_path(uri: &str) -> Result<PathBuf, CoreError> {
    let bytes = decode_file_uri(uri)?;
    let path = bytes_to_path(bytes);
    if !path.is_absolute() {
        return Err(CoreError::InvalidPath {
            path: path.display().to_string(),
            reason: "wallpaper URI must resolve to an absolute path".into(),
        });
    }
    Ok(path)
}

#[cfg(unix)]
fn bytes_to_path(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn bytes_to_path(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(&bytes).into_owned())
}

/// Builds a shell-free [`ScriptInvocation`] for `wallpaper.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_wallpaper_invocation(
    script: PathBuf,
    req: &WallpaperRequest,
    path: &Path,
    out_file: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let app_id = sanitize_text(&req.app_id);

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("wallpaper"),
        OsString::from("--path"),
        path.as_os_str().to_os_string(),
        OsString::from("--set-on"),
        OsString::from(req.set_on.as_str()),
        OsString::from("--out"),
        out_file.as_os_str().to_os_string(),
    ];
    if req.show_preview {
        args.push(OsString::from("--show-preview"));
    }
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("wallpaper"));
    env.insert("XDP_GIGAS_PATH".into(), path.as_os_str().to_os_string());
    env.insert(
        "XDP_GIGAS_SET_ON".into(),
        OsString::from(req.set_on.as_str()),
    );
    env.insert("XDP_GIGAS_SHOW_PREVIEW".into(), bool_env(req.show_preview));
    env.insert("XDP_GIGAS_OUT".into(), out_file.as_os_str().to_os_string());
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Returns `true` when the wallpaper script explicitly signalled cancellation (`cancel`) in its
/// output file. Empty output with exit status `0` means the wallpaper was applied successfully.
#[must_use]
pub fn is_wallpaper_cancelled(raw: &str) -> bool {
    raw.trim().eq_ignore_ascii_case("cancel")
}

#[cfg(test)]
mod tests;
