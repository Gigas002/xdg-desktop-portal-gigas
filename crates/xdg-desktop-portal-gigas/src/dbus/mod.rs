//! D-Bus portal server registration, lifecycle, and signal handling (`zbus` + `tokio`).

#[cfg(feature = "filechooser")]
pub mod filechooser;
#[cfg(feature = "filechooser")]
pub mod request;
#[cfg(feature = "filechooser")]
pub mod runner;

use std::future::poll_fn;
use std::pin::Pin;
#[cfg(feature = "filechooser")]
use std::sync::Arc;

#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_app::FileChooserService;
use zbus::connection::Builder;
use zbus::export::futures_core::Stream;
use zbus::fdo::DBusProxy;

use crate::error::CliError;
use crate::settings::Settings;

/// Well-known D-Bus service name owned by this portal backend.
pub const PORTAL_BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.gigas";

/// Standard D-Bus object path where XDG portal backend interfaces are exported.
pub const PORTAL_OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";

/// Starts the Tokio runtime and serves all enabled portal interfaces until shutdown or `NameLost`.
///
/// # Errors
///
/// Returns [`CliError::Dbus`] if the runtime, D-Bus connection, or name registration fails.
pub fn serve(settings: &Settings) -> Result<(), CliError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| CliError::Dbus(format!("failed to create async runtime: {err}")))?;

    runtime.block_on(serve_async(settings))
}

async fn serve_async(settings: &Settings) -> Result<(), CliError> {
    let mut builder = match &settings.bus_address {
        Some(addr) => Builder::address(addr.as_str()),
        None => Builder::session(),
    };

    builder = builder
        .name(PORTAL_BUS_NAME)
        .allow_name_replacements(true)
        .replace_existing_names(settings.replace);

    #[cfg(feature = "filechooser")]
    {
        let runner = runner::TokioScriptRunner::new(tokio::runtime::Handle::current());
        let service = Arc::new(FileChooserService::new(
            settings.filechooser.clone(),
            runner,
        ));
        let iface = filechooser::FileChooserInterface::new(service);
        builder = builder.serve_at(PORTAL_OBJECT_PATH, iface);
    }

    let conn = builder
        .build()
        .await
        .map_err(|err| CliError::Dbus(format!("failed to connect to D-Bus: {err}")))?;

    let dbus_proxy = DBusProxy::new(&conn).await.map_err(|err| {
        CliError::Dbus(format!(
            "failed to create org.freedesktop.DBus proxy: {err}"
        ))
    })?;
    let mut name_lost = dbus_proxy
        .receive_name_lost()
        .await
        .map_err(|err| CliError::Dbus(format!("failed to watch NameLost signal: {err}")))?;

    tracing::info!(
        bus_name = PORTAL_BUS_NAME,
        object_path = PORTAL_OBJECT_PATH,
        replace = settings.replace,
        "xdg-desktop-portal-gigas is ready"
    );

    tokio::select! {
        reason = wait_for_shutdown_signal() => {
            tracing::info!(reason, "shutting down portal daemon");
        }
        () = wait_for_name_lost(&mut name_lost, PORTAL_BUS_NAME) => {
            tracing::info!(bus_name = PORTAL_BUS_NAME, "lost D-Bus service name; exiting");
        }
    }

    drop(conn);
    Ok(())
}

async fn wait_for_name_lost(stream: &mut zbus::fdo::NameLostStream, target_name: &str) {
    loop {
        let next = poll_fn(|cx| Pin::new(&mut *stream).poll_next(cx)).await;
        match next {
            Some(signal) => {
                if let Ok(args) = signal.args()
                    && args.name.as_str() == target_name
                {
                    return;
                }
            }
            None => return,
        }
    }
}

async fn wait_for_shutdown_signal() -> &'static str {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigterm = match signal(SignalKind::terminate()) {
            Ok(s) => Some(s),
            Err(err) => {
                tracing::warn!(error = %err, "failed to install SIGTERM handler");
                None
            }
        };

        tokio::select! {
            _ = tokio::signal::ctrl_c() => "SIGINT",
            _ = async {
                match sigterm.as_mut() {
                    Some(s) => { s.recv().await; }
                    None => std::future::pending::<()>().await,
                }
            } => "SIGTERM",
        }
    }

    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        "SIGINT"
    }
}

#[cfg(test)]
mod tests;
