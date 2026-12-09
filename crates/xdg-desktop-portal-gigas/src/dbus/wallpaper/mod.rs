//! `org.freedesktop.impl.portal.Wallpaper` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, WallpaperService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::wallpaper::{WallpaperRequest, WallpaperTarget};
use zbus::{Connection, OwnedObjectPath, OwnedVariant};

use crate::dbus::extract::{extract_bool, extract_string};
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Wallpaper` at
/// `/org/freedesktop/portal/desktop`.
pub struct WallpaperInterface {
    service: Arc<WallpaperService<TokioScriptRunner>>,
}

impl WallpaperInterface {
    /// Creates a new Wallpaper interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<WallpaperService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Wallpaper")]
impl WallpaperInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }

    #[zbus(name = "SetWallpaperURI")]
    async fn set_wallpaper_uri(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        uri: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<u32> {
        let mut req = WallpaperRequest {
            app_id,
            uri,
            ..WallpaperRequest::default()
        };
        for (key, val) in &options {
            match key.as_str() {
                "show-preview" => {
                    req.show_preview =
                        extract_bool(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                "set-on" => {
                    let raw = extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                    req.set_on = raw
                        .parse::<WallpaperTarget>()
                        .map_err(|err| zbus::fdo::Error::InvalidArgs(err.to_string()))?;
                }
                other => {
                    tracing::debug!(option = other, "ignoring unsupported Wallpaper option");
                }
            }
        }

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.set_wallpaper_uri(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(res)) => Ok(res.response.as_u32()),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "SetWallpaperURI request failed");
                Ok(PortalResponse::Other.as_u32())
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "SetWallpaperURI worker task panicked");
                Ok(PortalResponse::Other.as_u32())
            }
        }
    }
}
