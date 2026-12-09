//! Shared shell-free script invocation representation used by all script-driven portals.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

/// Complete, shell-free process invocation for a user portal script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptInvocation {
    /// Executable script path.
    pub script: PathBuf,
    /// Explicit CLI arguments passed directly via `execve` (never through a shell).
    pub args: Vec<OsString>,
    /// Environment variables passed to the script (`extra_env` plus `XDP_GIGAS_*`).
    pub env: BTreeMap<String, OsString>,
}

/// Converts a boolean flag to `"1"` or `"0"` for `XDP_GIGAS_*` environment variables.
#[must_use]
pub fn bool_env(flag: bool) -> OsString {
    OsString::from(if flag { "1" } else { "0" })
}

/// Converts user-configured string environment variables into the base invocation map.
#[must_use]
pub fn base_env(extra_env: &BTreeMap<String, String>) -> BTreeMap<String, OsString> {
    extra_env
        .iter()
        .map(|(k, v)| (k.clone(), OsString::from(v)))
        .collect()
}

/// Appends `--flag <value>` to `args` when `value` is non-empty.
pub fn push_opt_arg(args: &mut Vec<OsString>, flag: &str, value: &str) {
    if !value.is_empty() {
        args.push(OsString::from(flag));
        args.push(OsString::from(value));
    }
}
