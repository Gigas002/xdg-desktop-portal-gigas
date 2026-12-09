//! `Settings` use-case service (`org.freedesktop.impl.portal.Settings`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use tempfile::NamedTempFile;
use xdg_desktop_portal_gigas_core::settings::{
    SettingValue, SettingsStore, build_settings_invocation, parse_settings_script_output,
};

use crate::cancel::CancelToken;
use crate::error::AppError;
use crate::resolver::resolve_script;
use crate::runner::{MAX_SCRIPT_OUTPUT_BYTES, ScriptRunner, read_bounded_output};

/// Runtime configuration for [`SettingsService`].
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// Static settings store populated from `config.toml`.
    pub store: SettingsStore,
    /// Optional dynamic override script (`settings.sh`); when `None`, reads are served purely
    /// from `store` with zero subprocess overhead.
    pub script: Option<PathBuf>,
    /// Directories searched when `script` is a bare filename.
    pub script_dirs: Vec<PathBuf>,
    /// Whether debug mode is forwarded to the optional override script.
    pub debug: bool,
    /// Extra environment variables passed to the optional override script.
    pub extra_env: BTreeMap<String, String>,
}

/// Serves `ReadAll`, `Read`, and `ReadOne` from static config plus optional dynamic script.
#[derive(Debug, Clone)]
pub struct SettingsService<R> {
    config: SettingsConfig,
    runner: R,
}

impl<R> SettingsService<R> {
    /// Creates a new settings service.
    #[must_use]
    pub const fn new(config: SettingsConfig, runner: R) -> Self {
        Self { config, runner }
    }

    /// Validates the optional override script if configured.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if `script` is configured but missing or not executable.
    pub fn validate_script(&self) -> Result<Option<PathBuf>, AppError> {
        match &self.config.script {
            Some(script) => resolve_script(script, &self.config.script_dirs).map(Some),
            None => Ok(None),
        }
    }
}

impl<R: ScriptRunner> SettingsService<R> {
    fn effective_store(&self) -> Result<SettingsStore, AppError> {
        let mut store = self.config.store.clone();
        if let Some(script_cfg) = &self.config.script {
            let script = resolve_script(script_cfg, &self.config.script_dirs)?;
            let out_file = NamedTempFile::new().map_err(|source| AppError::TempFile { source })?;
            let invocation = build_settings_invocation(
                script.clone(),
                out_file.path(),
                self.config.debug,
                &self.config.extra_env,
            )?;
            let outcome = self.runner.run(&invocation, &CancelToken::new())?;
            if !outcome.is_success() {
                return Err(AppError::ScriptFailed {
                    command: script,
                    status: outcome.exit_code,
                    stderr: outcome.stderr,
                });
            }
            let raw = read_bounded_output(out_file.path(), MAX_SCRIPT_OUTPUT_BYTES)?;
            let overrides = parse_settings_script_output(&raw)?;
            store.merge_overrides(overrides);
        }
        Ok(store)
    }

    /// Reads all settings matching the given XDG namespace glob patterns.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if an optional override script fails.
    pub fn read_all(
        &self,
        patterns: &[&str],
    ) -> Result<BTreeMap<String, BTreeMap<String, SettingValue>>, AppError> {
        let store = self.effective_store()?;
        Ok(store.read_all(patterns))
    }

    /// Reads a single setting by exact namespace and key.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if an optional override script fails.
    pub fn read_one(&self, namespace: &str, key: &str) -> Result<Option<SettingValue>, AppError> {
        let store = self.effective_store()?;
        Ok(store.read_one(namespace, key).cloned())
    }
}

#[cfg(test)]
mod tests;
