//! `org.freedesktop.impl.portal.Inhibit` and `org.freedesktop.impl.portal.Session` D-Bus
//! interface adapters.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;
use xdg_desktop_portal_gigas_app::{CancelToken, InhibitService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::inhibit::{InhibitFlags, InhibitRequest};
use zbus::message::Header;
use zbus::{Connection, ObjectServer, OwnedObjectPath, OwnedVariant};

use crate::dbus::extract::extract_string;
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// Tracks active `Inhibit` request cancellation tokens so daemon shutdown (`SIGTERM`, `SIGINT`,
/// or `NameLost`) terminates every held inhibitor immediately without leaking completed entries.
#[derive(Debug, Default)]
pub struct ActiveInhibits {
    next_id: AtomicU64,
    active: Mutex<ActiveInhibitState>,
    drained: Notify,
}

#[derive(Debug, Default)]
struct ActiveInhibitState {
    shutting_down: bool,
    tokens: HashMap<u64, CancelToken>,
    running: usize,
}

impl ActiveInhibits {
    /// Creates an empty tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `cancel` and returns an ID for removal once the inhibit finishes.
    ///
    /// If [`Self::cancel_and_wait`] was already invoked, cancels `cancel` immediately.
    pub fn insert(&self, cancel: CancelToken) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self
            .active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.running += 1;
        if guard.shutting_down {
            drop(guard);
            cancel.cancel();
            return id;
        }
        guard.tokens.insert(id, cancel);
        id
    }

    /// Removes a finished inhibit entry so completed requests never accumulate in memory.
    pub fn remove(&self, id: u64) {
        let notify = {
            let mut guard = self
                .active
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.tokens.remove(&id);
            guard.running = guard.running.saturating_sub(1);
            guard.running == 0
        };
        if notify {
            self.drained.notify_waiters();
        }
    }

    /// Marks the daemon as shutting down, cancels every active inhibit subprocess, and waits until
    /// all inhibitor tasks have terminated and reaped their child processes.
    pub async fn cancel_and_wait(&self) {
        let tokens: Vec<CancelToken> = {
            let mut guard = self
                .active
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.shutting_down = true;
            guard.tokens.drain().map(|(_, token)| token).collect()
        };
        for token in tokens {
            token.cancel();
        }

        loop {
            let notified = self.drained.notified();
            let remaining = {
                let guard = self
                    .active
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.running
            };
            if remaining == 0 {
                return;
            }
            notified.await;
        }
    }
}

/// Minimal `org.freedesktop.impl.portal.Session` D-Bus object exported for `CreateMonitor`.
pub struct SessionInterface;

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl SessionInterface {
    #[zbus(property, name = "version")]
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
    active: Arc<ActiveInhibits>,
}

impl InhibitInterface {
    /// Creates a new Inhibit interface backed by `service` and shutdown tracker `active`.
    #[must_use]
    pub const fn new(
        service: Arc<InhibitService<TokioScriptRunner>>,
        active: Arc<ActiveInhibits>,
    ) -> Self {
        Self { service, active }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Inhibit")]
impl InhibitInterface {
    #[zbus(property, name = "version")]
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

        // Validate script upfront so missing/non-executable inhibit.sh fails immediately on D-Bus.
        self.service
            .validate_script()
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let active_id = self.active.insert(cancel.clone());
        let active = Arc::clone(&self.active);
        let service = Arc::clone(&self.service);
        tokio::spawn(async move {
            let outcome =
                tokio::task::spawn_blocking(move || service.run_inhibit(&req, &cancel)).await;
            active.remove(active_id);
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
    ) -> zbus::fdo::Result<u32> {
        conn.object_server()
            .at(&session_handle, SessionInterface)
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
        Ok(PortalResponse::Success.as_u32())
    }

    async fn query_end_response(&self, _session_handle: OwnedObjectPath) -> zbus::fdo::Result<()> {
        Ok(())
    }

    #[zbus(signal)]
    async fn state_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        session_handle: OwnedObjectPath,
        state: HashMap<String, OwnedVariant>,
    ) -> zbus::Result<()>;
}
