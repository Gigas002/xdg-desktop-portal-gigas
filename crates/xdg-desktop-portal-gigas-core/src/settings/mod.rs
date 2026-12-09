//! Domain types, namespace glob matching, and script output parsing for
//! `org.freedesktop.impl.portal.Settings`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env};

/// Standard XDG appearance settings namespace.
pub const APPEARANCE_NAMESPACE: &str = "org.freedesktop.appearance";

/// XDG `org.freedesktop.appearance` `color-scheme` preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum ColorScheme {
    /// No preference (`0`).
    #[default]
    Default = 0,
    /// Prefer dark appearance (`1`).
    Dark = 1,
    /// Prefer light appearance (`2`).
    Light = 2,
}

impl ColorScheme {
    /// Returns the XDG specification `u32` value.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Returns the lowercase config string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

impl FromStr for ColorScheme {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "none" | "0" => Ok(Self::Default),
            "dark" | "prefer-dark" | "1" => Ok(Self::Dark),
            "light" | "prefer-light" | "2" => Ok(Self::Light),
            _ => Err(CoreError::InvalidSettingValue {
                key: "settings.color_scheme".into(),
                reason: format!("unknown color_scheme '{s}' (expected default, dark, or light)"),
            }),
        }
    }
}

/// XDG `org.freedesktop.appearance` `contrast` preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Contrast {
    /// Normal contrast (`0`).
    #[default]
    Normal = 0,
    /// High contrast (`1`).
    High = 1,
}

impl Contrast {
    /// Returns the XDG specification `u32` value.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Returns the lowercase config string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::High => "high",
        }
    }
}

impl FromStr for Contrast {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "normal" | "0" => Ok(Self::Normal),
            "high" | "1" => Ok(Self::High),
            _ => Err(CoreError::InvalidSettingValue {
                key: "settings.contrast".into(),
                reason: format!("unknown contrast '{s}' (expected normal or high)"),
            }),
        }
    }
}

/// Typed setting value served via `org.freedesktop.impl.portal.Settings`.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    /// Unsigned 32-bit integer (`u`).
    U32(u32),
    /// Signed 64-bit integer (`x`).
    I64(i64),
    /// 64-bit IEEE floating-point number (`d`), e.g. `text-scaling-factor`.
    F64(f64),
    /// Boolean (`b`).
    Bool(bool),
    /// UTF-8 string (`s`).
    Str(String),
    /// Normalized sRGB triple (`(ddd)`), e.g. `accent-color`.
    Rgb(f64, f64, f64),
}

/// In-memory store of namespaced portal settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsStore {
    /// Map of `namespace -> (key -> value)`.
    pub namespaces: BTreeMap<String, BTreeMap<String, SettingValue>>,
}

impl SettingsStore {
    /// Builds a [`SettingsStore`] from typed `org.freedesktop.appearance` settings plus any
    /// additional custom namespaces from `config.toml` (e.g. `org.gnome.desktop.interface`).
    #[must_use]
    pub fn from_appearance(
        color_scheme: ColorScheme,
        accent_color: Option<(f64, f64, f64)>,
        contrast: Contrast,
        mut extra_namespaces: BTreeMap<String, BTreeMap<String, SettingValue>>,
    ) -> Self {
        let appearance = extra_namespaces
            .entry(APPEARANCE_NAMESPACE.to_string())
            .or_default();
        appearance
            .entry("color-scheme".to_string())
            .or_insert(SettingValue::U32(color_scheme.as_u32()));
        appearance
            .entry("contrast".to_string())
            .or_insert(SettingValue::U32(contrast.as_u32()));
        if let Some((r, g, b)) = accent_color {
            appearance
                .entry("accent-color".to_string())
                .or_insert(SettingValue::Rgb(r, g, b));
        }

        Self {
            namespaces: extra_namespaces,
        }
    }

    /// Reads a single setting by exact namespace and key.
    #[must_use]
    pub fn read_one(&self, namespace: &str, key: &str) -> Option<&SettingValue> {
        self.namespaces.get(namespace)?.get(key)
    }

    /// Reads all settings whose namespace matches at least one pattern in `patterns`.
    ///
    /// Follows the XDG Settings portal spec:
    /// - An empty `patterns` slice or a `""` pattern matches all namespaces.
    /// - A pattern ending in `.*` matches any namespace starting with the prefix before `*` (or
    ///   equal to the prefix before `.*`).
    /// - Any other pattern matches exact namespace names.
    #[must_use]
    pub fn read_all(&self, patterns: &[&str]) -> BTreeMap<String, BTreeMap<String, SettingValue>> {
        if patterns.is_empty() || patterns.iter().any(|p| p.is_empty() || *p == "*") {
            return self.namespaces.clone();
        }

        self.namespaces
            .iter()
            .filter(|(ns, _)| patterns.iter().any(|pat| namespace_matches(ns, pat)))
            .map(|(ns, vals)| (ns.clone(), vals.clone()))
            .collect()
    }

    /// Merges overrides from a dynamic settings script over `self`.
    pub fn merge_overrides(&mut self, overrides: BTreeMap<String, BTreeMap<String, SettingValue>>) {
        for (ns, keys) in overrides {
            let entry = self.namespaces.entry(ns).or_default();
            for (k, v) in keys {
                entry.insert(k, v);
            }
        }
    }
}

/// Checks whether `namespace` matches an XDG Settings portal namespace glob pattern.
#[must_use]
pub fn namespace_matches(namespace: &str, pattern: &str) -> bool {
    if pattern.is_empty() || pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        namespace.starts_with(prefix)
            || prefix
                .strip_suffix('.')
                .is_some_and(|bare| namespace == bare)
    } else {
        namespace == pattern
    }
}

/// Parses an `#RRGGBB` hex accent color into normalized `0.0..=1.0` sRGB floats.
///
/// # Errors
///
/// Returns [`CoreError::InvalidColor`] if `hex` is not a valid 6-digit hex color.
pub fn parse_accent_color(hex: &str) -> Result<(f64, f64, f64), CoreError> {
    let trimmed = hex.trim();
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CoreError::InvalidColor {
            input: sanitize_text(hex),
            reason: "expected 6-digit hex color (#RRGGBB)".into(),
        });
    }
    let r = u8::from_str_radix(&digits[0..2], 16).map_err(|_| CoreError::InvalidColor {
        input: sanitize_text(hex),
        reason: "invalid hex digits".into(),
    })?;
    let g = u8::from_str_radix(&digits[2..4], 16).map_err(|_| CoreError::InvalidColor {
        input: sanitize_text(hex),
        reason: "invalid hex digits".into(),
    })?;
    let b = u8::from_str_radix(&digits[4..6], 16).map_err(|_| CoreError::InvalidColor {
        input: sanitize_text(hex),
        reason: "invalid hex digits".into(),
    })?;
    Ok((
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    ))
}

/// Builds a shell-free [`ScriptInvocation`] for an optional `settings.sh` override script.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_settings_invocation(
    script: PathBuf,
    out_file: &Path,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from("settings"),
        OsString::from("--out"),
        out_file.as_os_str().to_os_string(),
    ];
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from("settings"));
    env.insert("XDP_GIGAS_OUT".into(), out_file.as_os_str().to_os_string());
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

/// Parses tab-separated lines written by an optional `settings.sh` override script:
/// `namespace<TAB>key<TAB>type<TAB>value` where `type` is `u32`, `i64`, `f64`, `bool`, `str`, or `rgb`.
///
/// Blank lines and `#` comment lines are ignored.
///
/// # Errors
///
/// Returns [`CoreError::InvalidOutputLine`] on malformed lines or unparsable values.
pub fn parse_settings_script_output(
    raw: &str,
) -> Result<BTreeMap<String, BTreeMap<String, SettingValue>>, CoreError> {
    let mut out: BTreeMap<String, BTreeMap<String, SettingValue>> = BTreeMap::new();

    for (idx, line) in raw.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = line.trim_end_matches('\r').trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(4, '\t');
        let (Some(ns), Some(key), Some(ty), Some(val)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(CoreError::InvalidOutputLine {
                line: line_no,
                reason: "expected 4 tab-separated columns: namespace\\tkey\\ttype\\tvalue".into(),
            });
        };

        let parsed = match ty.trim().to_ascii_lowercase().as_str() {
            "u32" => {
                SettingValue::U32(
                    val.trim()
                        .parse()
                        .map_err(|_| CoreError::InvalidOutputLine {
                            line: line_no,
                            reason: format!("invalid u32 value '{val}'"),
                        })?,
                )
            }
            "i64" => {
                SettingValue::I64(
                    val.trim()
                        .parse()
                        .map_err(|_| CoreError::InvalidOutputLine {
                            line: line_no,
                            reason: format!("invalid i64 value '{val}'"),
                        })?,
                )
            }
            "f64" | "double" => {
                let parsed_f: f64 =
                    val.trim()
                        .parse()
                        .map_err(|_| CoreError::InvalidOutputLine {
                            line: line_no,
                            reason: format!("invalid f64 value '{val}'"),
                        })?;
                if !parsed_f.is_finite() {
                    return Err(CoreError::InvalidOutputLine {
                        line: line_no,
                        reason: format!("f64 value '{val}' must be finite"),
                    });
                }
                SettingValue::F64(parsed_f)
            }
            "bool" => SettingValue::Bool(match val.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => true,
                "false" | "0" => false,
                _ => {
                    return Err(CoreError::InvalidOutputLine {
                        line: line_no,
                        reason: format!("invalid bool value '{val}'"),
                    });
                }
            }),
            "str" | "string" => SettingValue::Str(sanitize_text(val)),
            "rgb" => {
                let (r, g, b) =
                    parse_accent_color(val).map_err(|e| CoreError::InvalidOutputLine {
                        line: line_no,
                        reason: e.to_string(),
                    })?;
                SettingValue::Rgb(r, g, b)
            }
            other => {
                return Err(CoreError::InvalidOutputLine {
                    line: line_no,
                    reason: format!(
                        "unknown setting type '{other}' (expected u32, i64, f64, bool, str, or rgb)"
                    ),
                });
            }
        };

        out.entry(sanitize_text(ns))
            .or_default()
            .insert(sanitize_text(key), parsed);
    }

    Ok(out)
}

#[cfg(test)]
mod tests;
