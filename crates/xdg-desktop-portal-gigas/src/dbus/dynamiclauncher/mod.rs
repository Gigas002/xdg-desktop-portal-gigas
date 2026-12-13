//! `org.freedesktop.impl.portal.DynamicLauncher` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, DynamicLauncherService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::dynamiclauncher::{
    LauncherRequest, LauncherType, SUPPORTED_LAUNCHER_TYPES,
};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::extract::{extract_bool, extract_string, extract_u32};
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

type Results = HashMap<String, OwnedVariant>;

/// Version of `org.freedesktop.impl.portal.DynamicLauncher` this backend implements.
pub const DYNAMICLAUNCHER_VERSION: u32 = 1;

/// `RequestInstallToken`'s answer when the app gets no token.
const TOKEN_DENIED: u32 = 2;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.DynamicLauncher` at
/// `/org/freedesktop/portal/desktop`.
pub struct DynamicLauncherInterface {
    service: Arc<DynamicLauncherService<TokioScriptRunner>>,
}

impl DynamicLauncherInterface {
    /// Creates a new DynamicLauncher interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<DynamicLauncherService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

fn failed(err: impl std::fmt::Display) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(err.to_string())
}

/// The image bytes of a serialized `GBytesIcon` (`('bytes', <ay>)`); `None` for any other
/// icon, which the script then doesn't see.
#[must_use]
pub fn icon_bytes(icon: &Variant<'_>) -> Option<Vec<u8>> {
    let icon = match icon {
        Variant::Variant(inner) => inner.as_ref(),
        other => other,
    };
    let Variant::Structure(fields) = icon else {
        return None;
    };
    let [kind, data] = fields.fields() else {
        return None;
    };
    if kind != &Variant::from("bytes") {
        return None;
    }
    let data = match data {
        Variant::Variant(inner) => inner.as_ref(),
        other => other,
    };
    Vec::<u8>::try_from(data.try_clone().ok()?).ok()
}

/// The request `PrepareInstall`'s arguments describe.
///
/// # Errors
///
/// A message naming the option with a wrong type or an unknown `launcher_type`.
pub fn launcher_request(
    app_id: String,
    name: String,
    options: &HashMap<String, OwnedVariant>,
) -> Result<LauncherRequest, String> {
    let launcher_type = match options.get("launcher_type") {
        Some(val) => LauncherType::from_bits(extract_u32("launcher_type", val)?)
            .map_err(|e| e.to_string())?,
        None => LauncherType::Application,
    };
    let target = options
        .get("target")
        .map(|val| extract_string("target", val))
        .transpose()?;
    let editable_name = options
        .get("editable_name")
        .map(|val| extract_bool("editable_name", val))
        .transpose()?
        .unwrap_or(true);
    Ok(LauncherRequest {
        app_id,
        name,
        launcher_type,
        target,
        editable_name,
    })
}

#[zbus::interface(name = "org.freedesktop.impl.portal.DynamicLauncher")]
impl DynamicLauncherInterface {
    #[allow(clippy::too_many_arguments)]
    async fn prepare_install(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        name: String,
        icon_v: OwnedVariant,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let req = match launcher_request(app_id, name, &options) {
            Ok(req) => req,
            Err(err) => {
                tracing::error!(error = %err, "PrepareInstall: invalid options");
                return Ok((PortalResponse::Other.as_u32(), Results::new()));
            }
        };
        let icon = icon_bytes(&icon_v);
        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(failed)?;
        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.prepare(&req, icon.as_deref(), &cancel))
                .await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(Some(chosen))) => {
                let mut results = Results::new();
                results.insert(
                    "name".into(),
                    Variant::from(chosen).try_into_owned().map_err(failed)?,
                );
                // The frontend reads `icon` as a `v` holding the serialized icon (as
                // xdg-desktop-portal-gtk's `g_variant_new_variant`): one level more than a{sv}.
                results.insert(
                    "icon".into(),
                    Variant::Variant(Box::new(Variant::from(icon_v)))
                        .try_into_owned()
                        .map_err(failed)?,
                );
                Ok((PortalResponse::Success.as_u32(), results))
            }
            Ok(Ok(None)) => Ok((PortalResponse::Cancelled.as_u32(), Results::new())),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "PrepareInstall failed");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "DynamicLauncher worker task panicked");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
        }
    }

    async fn request_install_token(
        &self,
        app_id: String,
        _options: HashMap<String, OwnedVariant>,
    ) -> u32 {
        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.grants_token(&app_id, &CancelToken::new()))
                .await;
        match outcome {
            Ok(Ok(true)) => PortalResponse::Success.as_u32(),
            Ok(Ok(false)) => TOKEN_DENIED,
            Ok(Err(err)) => {
                tracing::error!(error = %err, "RequestInstallToken failed; denying");
                TOKEN_DENIED
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "DynamicLauncher worker task panicked");
                TOKEN_DENIED
            }
        }
    }

    #[zbus(property, name = "SupportedLauncherTypes")]
    const fn supported_launcher_types(&self) -> u32 {
        SUPPORTED_LAUNCHER_TYPES
    }

    #[zbus(property, name = "version")]
    const fn version(&self) -> u32 {
        DYNAMICLAUNCHER_VERSION
    }
}

#[cfg(test)]
mod tests;
