//! `org.freedesktop.impl.portal.Background` D-Bus interface adapter.
//!
//! `RunningApplicationsChanged` is declared but never emitted: nothing watches the
//! compositor, and the frontend polls `GetAppState` on its own.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{BackgroundService, CancelToken};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::background::{AppState, AutostartRequest};
use zbus::object_server::SignalEmitter;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

type Results = HashMap<String, OwnedVariant>;

/// `EnableAutostart`'s flag for D-Bus activation.
const AUTOSTART_DBUS_ACTIVATABLE: u32 = 1;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Background` at
/// `/org/freedesktop/portal/desktop`.
pub struct BackgroundInterface {
    service: Arc<BackgroundService<TokioScriptRunner>>,
}

impl BackgroundInterface {
    /// Creates a new Background interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<BackgroundService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

fn failed(err: impl std::fmt::Display) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(err.to_string())
}

/// `GetAppState`'s `a{sv}`: each app's state as a `u`.
///
/// # Errors
///
/// A message when a value can't become a D-Bus variant.
pub fn app_state_vardict(states: BTreeMap<String, AppState>) -> Result<Results, String> {
    states
        .into_iter()
        .map(|(app, state)| {
            Variant::from(state.bits())
                .try_into_owned()
                .map(|v| (app, v))
                .map_err(|e| e.to_string())
        })
        .collect()
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Background")]
impl BackgroundInterface {
    async fn get_app_state(&self) -> zbus::fdo::Result<Results> {
        let service = Arc::clone(&self.service);
        let states = tokio::task::spawn_blocking(move || service.app_states(&CancelToken::new()))
            .await
            .map_err(failed)?
            .map_err(failed)?;
        app_state_vardict(states).map_err(zbus::fdo::Error::Failed)
    }

    async fn notify_background(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        name: String,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(failed)?;
        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.notify(&app_id, &name, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(choice)) => {
                let mut results = Results::new();
                results.insert(
                    "result".into(),
                    Variant::from(choice.bits())
                        .try_into_owned()
                        .map_err(failed)?,
                );
                Ok((PortalResponse::Success.as_u32(), results))
            }
            Ok(Err(err)) => {
                tracing::error!(error = %err, "NotifyBackground failed");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "Background worker task panicked");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
        }
    }

    async fn enable_autostart(
        &self,
        app_id: String,
        enable: bool,
        commandline: Vec<String>,
        flags: u32,
    ) -> zbus::fdo::Result<bool> {
        let req = AutostartRequest {
            app_id,
            enable,
            commandline,
            dbus_activatable: flags & AUTOSTART_DBUS_ACTIVATABLE != 0,
        };
        let service = Arc::clone(&self.service);
        tokio::task::spawn_blocking(move || service.autostart(&req, &CancelToken::new()))
            .await
            .map_err(failed)?
            .map_err(failed)
    }

    #[zbus(signal)]
    async fn running_applications_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests;
