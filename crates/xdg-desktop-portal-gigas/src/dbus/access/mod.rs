//! `org.freedesktop.impl.portal.Access` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{AccessService, CancelToken};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::access::AccessRequest;
use zbus::{Connection, OwnedObjectPath, OwnedVariant};

use crate::dbus::extract::{extract_bool, extract_string};
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Access` at
/// `/org/freedesktop/portal/desktop`.
pub struct AccessInterface {
    service: Arc<AccessService<TokioScriptRunner>>,
}

impl AccessInterface {
    /// Creates a new Access interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<AccessService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Access")]
impl AccessInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }

    #[allow(clippy::too_many_arguments)]
    async fn access_dialog(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        subtitle: String,
        body: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let mut req = AccessRequest {
            app_id,
            title,
            subtitle,
            body,
            ..AccessRequest::default()
        };
        for (key, val) in &options {
            match key.as_str() {
                "modal" => {
                    req.modal = extract_bool(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                "grant_label" => {
                    req.grant_label =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                "deny_label" => {
                    req.deny_label =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                other => {
                    tracing::debug!(option = other, "ignoring unsupported AccessDialog option");
                }
            }
        }

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.access_dialog(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(res)) => Ok((res.response.as_u32(), HashMap::new())),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "AccessDialog request failed");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "AccessDialog worker task panicked");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
        }
    }
}
