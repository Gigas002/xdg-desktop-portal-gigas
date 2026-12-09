//! `org.freedesktop.impl.portal.Screenshot` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, ScreenshotService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::screenshot::{PickColorRequest, ScreenshotRequest};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::extract::extract_bool;
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Screenshot` at
/// `/org/freedesktop/portal/desktop`.
pub struct ScreenshotInterface {
    service: Arc<ScreenshotService<TokioScriptRunner>>,
}

impl ScreenshotInterface {
    /// Creates a new Screenshot interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<ScreenshotService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Screenshot")]
impl ScreenshotInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    async fn screenshot(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let mut req = ScreenshotRequest {
            app_id,
            ..ScreenshotRequest::default()
        };
        for (key, val) in &options {
            match key.as_str() {
                "interactive" => {
                    req.interactive =
                        extract_bool(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                "modal" => {
                    req.modal = extract_bool(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                other => {
                    tracing::debug!(option = other, "ignoring unsupported Screenshot option");
                }
            }
        }

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.screenshot(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(res)) => {
                let mut map = HashMap::new();
                if res.response == PortalResponse::Success
                    && let Some(uri) = res.uri
                {
                    let val = Variant::from(uri)
                        .try_into_owned()
                        .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
                    map.insert("uri".to_string(), val);
                }
                Ok((res.response.as_u32(), map))
            }
            Ok(Err(err)) => {
                tracing::error!(error = %err, "Screenshot request failed");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "Screenshot worker task panicked");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
        }
    }

    async fn pick_color(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        _options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let req = PickColorRequest { app_id };

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.pick_color(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(res)) => {
                let mut map = HashMap::new();
                if res.response == PortalResponse::Success
                    && let Some(color) = res.color
                {
                    let val = Variant::from(color.as_tuple())
                        .try_into_owned()
                        .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
                    map.insert("color".to_string(), val);
                }
                Ok((res.response.as_u32(), map))
            }
            Ok(Err(err)) => {
                tracing::error!(error = %err, "PickColor request failed");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "PickColor worker task panicked");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
        }
    }
}
