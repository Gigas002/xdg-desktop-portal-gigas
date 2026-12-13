//! `org.freedesktop.impl.portal.ScreenCast` D-Bus adapter, with one
//! `org.freedesktop.impl.portal.Session` object per screencast session.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use xdg_desktop_portal_gigas_app::{CancelToken, ScreenCastResult, ScreenCastService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::screencast::{
    CursorMode, RESTORE_VENDOR, RESTORE_VERSION, ScreenCastRequest, SourceTypes,
};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{Connection, ObjectServer, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::active::ActiveScripts;
use crate::dbus::extract::{extract_restore_text, extract_u32};
use crate::dbus::request::RequestRegistration;
use crate::dbus::stream::TokioStreamRunner;

type Results = HashMap<String, OwnedVariant>;

/// A screencast session: what `SelectSources` asked for, and the token that stops its
/// script.
pub struct ScreenCastSession {
    request: Mutex<ScreenCastRequest>,
    cancel: CancelToken,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl ScreenCastSession {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }

    async fn close(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<()> {
        self.cancel.cancel();
        if let Some(path) = header.path() {
            let _ = server.remove::<Self, _>(path).await;
        }
        Ok(())
    }

    #[zbus(signal)]
    async fn closed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// D-Bus adapter exposing `org.freedesktop.impl.portal.ScreenCast` at
/// `/org/freedesktop/portal/desktop`.
pub struct ScreenCastInterface {
    service: Arc<ScreenCastService<TokioStreamRunner>>,
    active: Arc<ActiveScripts>,
}

impl ScreenCastInterface {
    /// Creates a new ScreenCast interface backed by `service` and shutdown tracker `active`.
    #[must_use]
    pub const fn new(
        service: Arc<ScreenCastService<TokioStreamRunner>>,
        active: Arc<ActiveScripts>,
    ) -> Self {
        Self { service, active }
    }
}

fn failed(err: impl std::fmt::Display) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(err.to_string())
}

fn owned(value: Variant<'_>) -> zbus::fdo::Result<OwnedVariant> {
    value.try_into_owned().map_err(failed)
}

#[zbus::interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl ScreenCastInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        5
    }

    #[zbus(property)]
    fn available_source_types(&self) -> u32 {
        SourceTypes::AVAILABLE.bits()
    }

    #[zbus(property)]
    fn available_cursor_modes(&self) -> u32 {
        CursorMode::AVAILABLE
    }

    async fn create_session(
        &self,
        #[zbus(connection)] conn: &Connection,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        app_id: String,
        _options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let session = ScreenCastSession {
            request: Mutex::new(ScreenCastRequest {
                app_id,
                types: SourceTypes::requested(0),
                ..ScreenCastRequest::default()
            }),
            cancel: CancelToken::new(),
        };
        let existing = conn
            .object_server()
            .at(&session_handle, session)
            .await
            .map_err(failed)?;
        if existing.is_some() {
            return Err(zbus::fdo::Error::InvalidArgs(format!(
                "session {session_handle} already exists"
            )));
        }
        Ok((PortalResponse::Success.as_u32(), Results::new()))
    }

    async fn select_sources(
        &self,
        #[zbus(connection)] conn: &Connection,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let session = session(conn, &session_handle).await?;
        let session = session.get().await;
        let mut req = session
            .request
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let invalid = zbus::fdo::Error::InvalidArgs;
        for (key, val) in &options {
            match key.as_str() {
                "types" => {
                    req.types = SourceTypes::requested(extract_u32(key, val).map_err(invalid)?)
                }
                "cursor_mode" => {
                    req.cursor = CursorMode::requested(extract_u32(key, val).map_err(invalid)?);
                }
                "persist_mode" => req.persist_mode = extract_u32(key, val).map_err(invalid)?,
                "restore_data" => req.restore = extract_restore_text(val),
                other => {
                    tracing::debug!(option = other, "ignoring unsupported SelectSources option")
                }
            }
        }
        Ok((PortalResponse::Success.as_u32(), Results::new()))
    }

    async fn start(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        _parent_window: String,
        _options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let session_ref = session(conn, &session_handle).await?;
        let (req, cancel) = {
            let session = session_ref.get().await;
            let req = session
                .request
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            (req, session.cancel.clone())
        };
        self.service.validate_script().map_err(failed)?;

        // Request.Close while the picker is up cancels the session's script.
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(failed)?;
        let active_id = self.active.insert(cancel.clone());
        let service = Arc::clone(&self.service);
        let worker_req = req.clone();
        let worker_cancel = cancel.clone();
        let outcome =
            tokio::task::spawn_blocking(move || service.start(&worker_req, &worker_cancel)).await;
        reg.unregister().await;

        let started = match outcome {
            Ok(Ok(ScreenCastResult::Started(started))) => started,
            Ok(Ok(ScreenCastResult::Cancelled)) => {
                self.active.remove(active_id);
                return Ok((PortalResponse::Cancelled.as_u32(), Results::new()));
            }
            Ok(Err(err)) => {
                self.active.remove(active_id);
                tracing::error!(error = %err, "ScreenCast Start failed");
                return Ok((PortalResponse::Other.as_u32(), Results::new()));
            }
            Err(join_err) => {
                self.active.remove(active_id);
                cancel.cancel();
                tracing::error!(error = %join_err, "ScreenCast worker task panicked");
                return Ok((PortalResponse::Other.as_u32(), Results::new()));
            }
        };

        let mut results = Results::new();
        let mut props: HashMap<String, OwnedVariant> = HashMap::new();
        props.insert(
            "source_type".into(),
            OwnedVariant::from(started.source_type.bits()),
        );
        let streams = vec![(started.node_id, props)];
        results.insert("streams".into(), owned(Variant::from(streams))?);
        if let Some(restore) = &started.restore {
            let data = (
                RESTORE_VENDOR.to_owned(),
                RESTORE_VERSION,
                Variant::from(restore.clone()),
            );
            results.insert("restore_data".into(), owned(Variant::from(data))?);
            results.insert(
                "persist_mode".into(),
                owned(Variant::from(req.persist_mode.min(2)))?,
            );
        }

        // The stream lives until Session.Close (which kills the script) or the script
        // exits on its own (which closes the session).
        let active = Arc::clone(&self.active);
        let process = started.process;
        tokio::spawn(async move {
            let exited = process.wait().await;
            active.remove(active_id);
            if exited {
                tracing::info!(session = %session_handle, "screencast script exited; closing the session");
                // Gone before Closed is announced, so no one reacting to it finds it.
                let emitter = session_ref.signal_emitter().clone();
                let server = emitter.connection().object_server();
                let _ = server.remove::<ScreenCastSession, _>(&session_handle).await;
                let _ = ScreenCastSession::closed(&emitter).await;
            }
        });

        Ok((PortalResponse::Success.as_u32(), results))
    }
}

async fn session(
    conn: &Connection,
    path: &OwnedObjectPath,
) -> zbus::fdo::Result<zbus::object_server::InterfaceRef<ScreenCastSession>> {
    conn.object_server()
        .interface::<_, ScreenCastSession>(path)
        .await
        .map_err(|_| zbus::fdo::Error::InvalidArgs(format!("no screencast session {path}")))
}

#[cfg(test)]
mod tests;
