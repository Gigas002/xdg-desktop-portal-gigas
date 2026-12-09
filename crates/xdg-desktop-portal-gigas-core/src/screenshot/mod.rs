//! Domain rules, script invocation, and output parsers for `org.freedesktop.impl.portal.Screenshot`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// Normalized sRGB color with each channel in `0.0..=1.0`, as required by `PickColor`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbColor {
    /// Red channel (`0.0..=1.0`).
    pub r: f64,
    /// Green channel (`0.0..=1.0`).
    pub g: f64,
    /// Blue channel (`0.0..=1.0`).
    pub b: f64,
}

impl RgbColor {
    /// Constructs a validated [`RgbColor`], rejecting non-finite or out-of-range channels.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidColor`] if any channel is outside `0.0..=1.0` or non-finite.
    pub fn new(r: f64, g: f64, b: f64) -> Result<Self, CoreError> {
        for (name, val) in [("r", r), ("g", g), ("b", b)] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(CoreError::InvalidColor {
                    input: format!("{r}, {g}, {b}"),
                    reason: format!("channel '{name}' ({val}) must be within 0.0..=1.0"),
                });
            }
        }
        Ok(Self { r, g, b })
    }

    /// Converts 8-bit sRGB channels (`0..=255`) into normalized `0.0..=1.0` floats.
    #[must_use]
    pub fn from_u8(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: f64::from(r) / 255.0,
            g: f64::from(g) / 255.0,
            b: f64::from(b) / 255.0,
        }
    }

    /// Returns `(r, g, b)` tuple for D-Bus `(ddd)` encoding.
    #[must_use]
    pub const fn as_tuple(self) -> (f64, f64, f64) {
        (self.r, self.g, self.b)
    }
}

/// Request payload for `org.freedesktop.impl.portal.Screenshot.Screenshot`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenshotRequest {
    /// Requesting application ID.
    pub app_id: String,
    /// Whether the user should interactively choose the capture region/options.
    pub interactive: bool,
    /// Whether the dialog should be modal.
    pub modal: bool,
}

/// Request payload for `org.freedesktop.impl.portal.Screenshot.PickColor`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickColorRequest {
    /// Requesting application ID.
    pub app_id: String,
}

/// Builds a shell-free [`ScriptInvocation`] for `screenshot.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_screenshot_invocation(
    script: PathBuf,
    req: &ScreenshotRequest,
    image_out: &Path,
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
        OsString::from("screenshot"),
        OsString::from("--out"),
        out_file.as_os_str().to_os_string(),
        OsString::from("--image-out"),
        image_out.as_os_str().to_os_string(),
    ];
    if req.interactive {
        args.push(OsString::from("--interactive"));
    }
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("screenshot"));
    env.insert("XDP_GIGAS_INTERACTIVE".into(), bool_env(req.interactive));
    env.insert("XDP_GIGAS_OUT".into(), out_file.as_os_str().to_os_string());
    env.insert(
        "XDP_GIGAS_IMAGE_OUT".into(),
        image_out.as_os_str().to_os_string(),
    );
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Builds a shell-free [`ScriptInvocation`] for `colorpicker.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_colorpicker_invocation(
    script: PathBuf,
    req: &PickColorRequest,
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
        OsString::from("pick-color"),
        OsString::from("--out"),
        out_file.as_os_str().to_os_string(),
    ];
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("pick-color"));
    env.insert("XDP_GIGAS_OUT".into(), out_file.as_os_str().to_os_string());
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Parses the output file written by `screenshot.sh`.
///
/// Empty/whitespace-only output means the user cancelled (`Ok(None)`). Otherwise expects a single
/// absolute file path.
///
/// # Errors
///
/// Returns [`CoreError::InvalidOutputLine`] on NUL bytes, relative paths, or multiple paths.
pub fn parse_screenshot_output(raw: &str) -> Result<Option<PathBuf>, CoreError> {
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

    if let Some((extra_line, _)) = lines.next() {
        return Err(CoreError::InvalidOutputLine {
            line: extra_line,
            reason: "screenshot script must write at most one path".into(),
        });
    }

    if first.contains('\0') {
        return Err(CoreError::InvalidOutputLine {
            line: line_no,
            reason: "path contains NUL byte".into(),
        });
    }

    let path = PathBuf::from(first);
    if !path.is_absolute() {
        return Err(CoreError::InvalidOutputLine {
            line: line_no,
            reason: format!("screenshot path '{first}' must be absolute"),
        });
    }

    Ok(Some(path))
}

/// Parses the color string written by `colorpicker.sh`.
///
/// Empty/whitespace-only output means the user cancelled (`Ok(None)`).
///
/// Supported formats (matching `wayshot --color hex|hex-alpha|rgb|rgba` and raw triples):
/// - `#RRGGBB`, `#RRGGBBAA`, `RRGGBB`, `RRGGBBAA`
/// - `rgb(R, G, B)`, `rgba(R, G, B, A)` (integer `0..=255` or float `0.0..=1.0`)
/// - `R G B` or `R, G, B` (integer `0..=255` or float `0.0..=1.0`)
///
/// # Errors
///
/// Returns [`CoreError::InvalidColor`] when the text cannot be parsed into valid sRGB channels.
pub fn parse_color_output(raw: &str) -> Result<Option<RgbColor>, CoreError> {
    let Some(first) = raw
        .lines()
        .map(|l| l.trim_end_matches('\r').trim())
        .find(|l| !l.is_empty())
    else {
        return Ok(None);
    };

    parse_color_str(first).map(Some)
}

/// Parses a non-empty color string into a normalized [`RgbColor`].
///
/// # Errors
///
/// Returns [`CoreError::InvalidColor`] if the string is malformed or out of range.
pub fn parse_color_str(input: &str) -> Result<RgbColor, CoreError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(CoreError::InvalidColor {
            input: sanitize_text(input),
            reason: "color string is empty".into(),
        });
    }

    // Hex form: #RRGGBB, #RRGGBBAA, RRGGBB, RRGGBBAA
    let hex_candidate = s.strip_prefix('#').unwrap_or(s);
    if (hex_candidate.len() == 6 || hex_candidate.len() == 8)
        && hex_candidate.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let r =
            u8::from_str_radix(&hex_candidate[0..2], 16).map_err(|_| invalid(input, "bad hex"))?;
        let g =
            u8::from_str_radix(&hex_candidate[2..4], 16).map_err(|_| invalid(input, "bad hex"))?;
        let b =
            u8::from_str_radix(&hex_candidate[4..6], 16).map_err(|_| invalid(input, "bad hex"))?;
        return Ok(RgbColor::from_u8(r, g, b));
    }

    // rgb(...) / rgba(...) wrapper
    let inner = if let Some(rest) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("RGBA("))
        .or_else(|| s.strip_prefix("rgb("))
        .or_else(|| s.strip_prefix("RGB("))
    {
        rest.strip_suffix(')')
            .ok_or_else(|| invalid(input, "missing closing ')'"))?
    } else {
        s
    };

    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|p| !p.is_empty())
        .collect();

    if parts.len() != 3 && parts.len() != 4 {
        return Err(invalid(
            input,
            "expected #RRGGBB, rgb(r, g, b), or 3 space/comma-separated RGB values",
        ));
    }

    let rgb_parts = &parts[..3];
    let has_decimal = rgb_parts.iter().any(|p| p.contains('.'));

    if has_decimal {
        let r: f64 = rgb_parts[0]
            .parse()
            .map_err(|_| invalid(input, "invalid float for red channel"))?;
        let g: f64 = rgb_parts[1]
            .parse()
            .map_err(|_| invalid(input, "invalid float for green channel"))?;
        let b: f64 = rgb_parts[2]
            .parse()
            .map_err(|_| invalid(input, "invalid float for blue channel"))?;
        RgbColor::new(r, g, b)
    } else {
        let r: u8 = rgb_parts[0]
            .parse()
            .map_err(|_| invalid(input, "expected 0..=255 integer for red channel"))?;
        let g: u8 = rgb_parts[1]
            .parse()
            .map_err(|_| invalid(input, "expected 0..=255 integer for green channel"))?;
        let b: u8 = rgb_parts[2]
            .parse()
            .map_err(|_| invalid(input, "expected 0..=255 integer for blue channel"))?;
        Ok(RgbColor::from_u8(r, g, b))
    }
}

fn invalid(input: &str, reason: &str) -> CoreError {
    CoreError::InvalidColor {
        input: sanitize_text(input),
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests;
