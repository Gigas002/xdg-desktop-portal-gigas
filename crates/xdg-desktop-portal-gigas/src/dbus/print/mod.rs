//! `org.freedesktop.impl.portal.Print` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, PrepareRequest, PrintRequest, PrintService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::print::PrintSettings;
use zbus::{Connection, OwnedFd, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::extract::extract_u32;
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

type Results = HashMap<String, OwnedVariant>;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Print` at
/// `/org/freedesktop/portal/desktop`.
pub struct PrintInterface {
    service: Arc<PrintService<TokioScriptRunner>>,
}

impl PrintInterface {
    /// Creates a new Print interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<PrintService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

fn failed(err: impl std::fmt::Display) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(err.to_string())
}

/// The string-valued entries of an `a{sv}` of print settings; others are skipped (GTK's
/// print settings are all strings).
#[must_use]
pub fn settings_of(vardict: &HashMap<String, OwnedVariant>) -> PrintSettings {
    vardict
        .iter()
        .filter_map(|(key, val)| {
            let text = String::try_from(val.try_clone().ok()?).ok()?;
            Some((key.clone(), text))
        })
        .collect()
}

/// Print settings as an `a{sv}` of strings.
///
/// # Errors
///
/// A message when a value can't become a D-Bus variant.
pub fn vardict_of(settings: PrintSettings) -> Result<Results, String> {
    settings
        .into_iter()
        .map(|(key, value)| {
            Variant::from(value)
                .try_into_owned()
                .map(|v| (key, v))
                .map_err(|e| e.to_string())
        })
        .collect()
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Print")]
impl PrintInterface {
    #[allow(clippy::too_many_arguments)]
    async fn prepare_print(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        settings: HashMap<String, OwnedVariant>,
        page_setup: HashMap<String, OwnedVariant>,
        _options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let req = PrepareRequest {
            app_id,
            title,
            settings: settings_of(&settings),
        };
        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(failed)?;
        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.prepare(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(Some(prepared))) => {
                let mut results = Results::new();
                let chosen = vardict_of(prepared.settings).map_err(failed)?;
                results.insert(
                    "settings".into(),
                    Variant::from(chosen).try_into_owned().map_err(failed)?,
                );
                results.insert(
                    "page-setup".into(),
                    Variant::from(page_setup).try_into_owned().map_err(failed)?,
                );
                results.insert(
                    "token".into(),
                    Variant::from(prepared.token)
                        .try_into_owned()
                        .map_err(failed)?,
                );
                Ok((PortalResponse::Success.as_u32(), results))
            }
            Ok(Ok(None)) => Ok((PortalResponse::Cancelled.as_u32(), Results::new())),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "PreparePrint failed");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "Print worker task panicked");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn print(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        fd: OwnedFd,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let mut req = PrintRequest {
            app_id,
            title,
            token: None,
        };
        if let Some(val) = options.get("token") {
            req.token = Some(extract_u32("token", val).map_err(zbus::fdo::Error::InvalidArgs)?);
        }
        let mut document = std::fs::File::from(std::os::fd::OwnedFd::from(fd));
        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(failed)?;
        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.print(&req, &mut document, &cancel)).await;
        reg.unregister().await;

        let response = match outcome {
            Ok(Ok(response)) => response,
            Ok(Err(err)) => {
                tracing::error!(error = %err, "Print failed");
                PortalResponse::Other
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "Print worker task panicked");
                PortalResponse::Other
            }
        };
        Ok((response.as_u32(), Results::new()))
    }
}

#[cfg(test)]
mod tests;
