//! Domain rules and script invocation for `org.freedesktop.impl.portal.Print`.
//!
//! One script, two modes: `prepare` asks the user and writes the chosen settings as
//! `key=value` lines; `print` prints a document with settings from an earlier `prepare`
//! (or none, when the app skipped it: then the script asks).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::portal::sanitize_text;
use crate::script::{ScriptInvocation, base_env, bool_env, push_opt_arg};

/// Print settings: GTK's string keys and values (`printer`, `n-copies`, `print-pages` ...).
pub type PrintSettings = BTreeMap<String, String>;

/// Which half of printing the script does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintMode {
    /// `PreparePrint`: pick a printer and settings.
    Prepare,
    /// `Print`: print the document.
    Print,
}

impl PrintMode {
    /// The name scripts get (`prepare`, `print`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Prepare => "prepare",
            Self::Print => "print",
        }
    }
}

/// One script run's inputs.
#[derive(Debug, Clone, Copy)]
pub struct PrintJob<'a> {
    /// Which half.
    pub mode: PrintMode,
    /// Requesting application ID.
    pub app_id: &'a str,
    /// The dialog's title.
    pub title: &'a str,
    /// Where the script writes its answer.
    pub out: &'a Path,
    /// The settings file: the app's (prepare) or the chosen ones (print).
    pub settings: &'a Path,
    /// The document to print (print only).
    pub document: Option<&'a Path>,
}

fn clean(text: &str) -> Option<String> {
    let text = sanitize_text(text.trim());
    (!text.is_empty()).then_some(text)
}

/// Settings as `key=value` lines. A key that is empty or holds `=` is left out: no line
/// could carry it.
#[must_use]
pub fn format_settings(settings: &PrintSettings) -> String {
    let mut out = String::new();
    for (key, value) in settings {
        let Some(key) = clean(key).filter(|k| !k.contains('=')) else {
            continue;
        };
        out.push_str(&key);
        out.push('=');
        out.push_str(&sanitize_text(value));
        out.push('\n');
    }
    out
}

/// Parses `key=value` lines; `None` when there are none (the user cancelled).
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for a line without `=` or with an empty key.
pub fn parse_settings(raw: &str) -> Result<Option<PrintSettings>, CoreError> {
    let mut settings = PrintSettings::new();
    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match line.split_once('=') {
            Some((key, value)) if !key.trim().is_empty() => {
                settings.insert(sanitize_text(key.trim()), sanitize_text(value.trim()));
            }
            _ => {
                return Err(CoreError::InvalidScriptOutput {
                    what: "print setting",
                    input: sanitize_text(line),
                    reason: "expected `key=value`".into(),
                });
            }
        }
    }
    Ok((!settings.is_empty()).then_some(settings))
}

/// Parses `print`'s answer: empty when printed, `cancel` when cancelled (`true`).
///
/// # Errors
///
/// [`CoreError::InvalidScriptOutput`] for anything else.
pub fn parse_print_output(raw: &str) -> Result<bool, CoreError> {
    match raw.trim() {
        "" => Ok(false),
        "cancel" => Ok(true),
        other => Err(CoreError::InvalidScriptOutput {
            what: "print answer",
            input: sanitize_text(other),
            reason: "write nothing, or `cancel`".into(),
        }),
    }
}

/// Builds a shell-free [`ScriptInvocation`] for `print.sh`.
///
/// # Errors
///
/// Returns [`CoreError::EmptyScriptCommand`] if `script` is empty.
pub fn build_print_invocation(
    script: PathBuf,
    job: PrintJob<'_>,
    debug: bool,
    extra_env: &BTreeMap<String, String>,
) -> Result<ScriptInvocation, CoreError> {
    if script.as_os_str().is_empty() {
        return Err(CoreError::EmptyScriptCommand);
    }
    let app_id = sanitize_text(job.app_id);
    let title = sanitize_text(job.title);

    let mut args = vec![
        OsString::from("--mode"),
        OsString::from(job.mode.name()),
        OsString::from("--out"),
        job.out.as_os_str().to_owned(),
    ];
    push_opt_arg(&mut args, "--title", &title);
    push_opt_arg(&mut args, "--app-id", &app_id);
    if debug {
        args.push(OsString::from("--debug"));
    }

    let mut env = base_env(extra_env);
    env.insert("XDP_GIGAS_MODE".into(), OsString::from(job.mode.name()));
    env.insert("XDP_GIGAS_TITLE".into(), OsString::from(title));
    env.insert(
        "XDP_GIGAS_SETTINGS_FILE".into(),
        job.settings.as_os_str().to_owned(),
    );
    if let Some(document) = job.document {
        env.insert("XDP_GIGAS_FILE".into(), document.as_os_str().to_owned());
    }
    env.insert("XDP_GIGAS_OUT".into(), job.out.as_os_str().to_owned());
    env.insert("XDP_GIGAS_APP_ID".into(), OsString::from(app_id));
    env.insert("XDP_GIGAS_DEBUG".into(), bool_env(debug));

    Ok(ScriptInvocation { script, args, env })
}

#[cfg(test)]
mod tests;
