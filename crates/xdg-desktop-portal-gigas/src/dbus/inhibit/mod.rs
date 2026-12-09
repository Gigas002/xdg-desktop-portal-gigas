//! `org.freedesktop.impl.portal.Inhibit` and `org.freedesktop.impl.portal.Session` D-Bus
//! interface adapters.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, InhibitService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::inhibit::{InhibitFlags, InhibitRequest};
use zbus::message::Header;
use zbus::{Connection, ObjectServer, OwnedObjectPath, OwnedVariant};

use crate::dbus::extract::extract_string;
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// Minimal `org.freedesktop.impl.portal.Session` D-Bus object exported for `CreateMonitor`.
pub struct SessionInterface;

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl SessionInterface {
    #[zbus(property)]
    fn version(&self) -> u32 {
        1
    }

    async fn close(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<()> {
        if let Some(path) = header.path() {
            let _ = server.remove::<Self, _>(path).await;
        }
        Ok(())
    }

    #[zbus(signal)]
    async fn closed(emitter: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
}

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Inhibit` at
/// `/org/freedesktop/portal/desktop`.
pub struct InhibitInterface {
    service: Arc<InhibitService<TokioScriptRunner>>,
}

impl InhibitInterface {
    /// Creates a new Inhibit interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<InhibitService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Inhibit")]
impl InhibitInterface {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    async fn inhibit(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _window: String,
        flags: u32,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<()> {
        let mut req = InhibitRequest {
            app_id,
            flags: InhibitFlags::from_bits_truncate(flags),
            reason: None,
        };
        for (key, val) in &options {
            match key.as_str() {
                "reason" => {
                    req.reason =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                other => {
                    tracing::debug!(option = other, "ignoring unsupported Inhibit option");
                }
            }
        }

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        tokio::spawn(async move {
            let outcome =
                tokio::task::spawn_blocking(move || service.run_inhibit(&req, &cancel)).await;
            reg.unregister().await;
            match outcome {
                Ok(Ok(())) => {}
                Ok(Err(err)) => {
                    tracing::error!(error = %err, "Inhibit script exited with error");
                }
                Err(join_err) => {
                    tracing::error!(error = %join_err, "Inhibit worker task panicked");
                }
            }
        });

        Ok(())
    }

    async fn create_monitor(
        &self,
        #[zbus(connection)] conn: &Connection,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        _window: String,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        conn.object_server()
            .at(&session_handle, SessionInterface)
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
        Ok((PortalResponse::Success.as_u32(), HashMap::new()))
    }

    async fn query_end_response(&self, _session_handle: OwnedObjectPath) -> zbus::fdo::Result<()> {
        Ok(())
    }
}
