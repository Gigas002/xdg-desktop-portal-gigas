//! `org.freedesktop.impl.portal.Settings` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::SettingsService;
use xdg_desktop_portal_gigas_core::settings::SettingValue;
use zbus::{OwnedVariant, Variant};

use crate::dbus::runner::TokioScriptRunner;

/// D-Bus error returned by `org.freedesktop.impl.portal.Settings`.
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.portal.Error")]
pub enum SettingsPortalError {
    /// Underlying `zbus` transport error.
    #[zbus(error)]
    ZBus(zbus::Error),
    /// Requested namespace or key does not exist.
    NotFound(String),
    /// Internal or script failure while resolving settings.
    Failed(String),
}

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Settings` at
/// `/org/freedesktop/portal/desktop`.
pub struct SettingsInterface {
    service: Arc<SettingsService<TokioScriptRunner>>,
}

impl SettingsInterface {
    /// Creates a new Settings interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<SettingsService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Settings")]
impl SettingsInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    async fn read_all(
        &self,
        namespaces: Vec<String>,
    ) -> Result<HashMap<String, HashMap<String, OwnedVariant>>, SettingsPortalError> {
        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || {
            let refs: Vec<&str> = namespaces.iter().map(String::as_str).collect();
            service.read_all(&refs)
        })
        .await
        .map_err(|err| SettingsPortalError::Failed(err.to_string()))?
        .map_err(|err| SettingsPortalError::Failed(err.to_string()))?;

        let mut out = HashMap::with_capacity(outcome.len());
        for (ns, kv) in outcome {
            let mut inner = HashMap::with_capacity(kv.len());
            for (k, v) in kv {
                inner.insert(k, setting_value_to_variant(v)?);
            }
            out.insert(ns, inner);
        }
        Ok(out)
    }

    async fn read(
        &self,
        namespace: String,
        key: String,
    ) -> Result<OwnedVariant, SettingsPortalError> {
        self.read_one_inner(namespace, key).await
    }

    async fn read_one(
        &self,
        namespace: String,
        key: String,
    ) -> Result<OwnedVariant, SettingsPortalError> {
        self.read_one_inner(namespace, key).await
    }

    #[zbus(signal)]
    async fn setting_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: OwnedVariant,
    ) -> zbus::Result<()>;
}

impl SettingsInterface {
    async fn read_one_inner(
        &self,
        namespace: String,
        key: String,
    ) -> Result<OwnedVariant, SettingsPortalError> {
        let service = Arc::clone(&self.service);
        let ns_clone = namespace.clone();
        let key_clone = key.clone();
        let found = tokio::task::spawn_blocking(move || service.read_one(&ns_clone, &key_clone))
            .await
            .map_err(|err| SettingsPortalError::Failed(err.to_string()))?
            .map_err(|err| SettingsPortalError::Failed(err.to_string()))?;

        match found {
            Some(val) => setting_value_to_variant(val),
            None => Err(SettingsPortalError::NotFound(format!(
                "requested setting '{namespace}.{key}' not found"
            ))),
        }
    }
}

fn setting_value_to_variant(val: SettingValue) -> Result<OwnedVariant, SettingsPortalError> {
    let variant = match val {
        SettingValue::U32(u) => Variant::from(u),
        SettingValue::I64(i) => Variant::from(i),
        SettingValue::F64(f) => Variant::from(f),
        SettingValue::Bool(b) => Variant::from(b),
        SettingValue::Str(s) => Variant::from(s),
        SettingValue::Rgb(r, g, b) => Variant::from((r, g, b)),
    };
    variant
        .try_into_owned()
        .map_err(|err| SettingsPortalError::Failed(err.to_string()))
}
