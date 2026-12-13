//! D-Bus portal server registration, lifecycle, and signal handling (`zbus` + `tokio`).

#[cfg(feature = "access")]
pub mod access;
#[cfg(feature = "account")]
pub mod account;
#[cfg(any(feature = "inhibit", feature = "screencast"))]
pub mod active;
#[cfg(feature = "appchooser")]
pub mod appchooser;
#[cfg(feature = "background")]
pub mod background;
#[cfg(feature = "dynamiclauncher")]
pub mod dynamiclauncher;
#[cfg(feature = "email")]
pub mod email;
#[cfg(any(
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "dynamiclauncher",
))]
pub mod extract;
#[cfg(feature = "filechooser")]
pub mod filechooser;
#[cfg(feature = "inhibit")]
pub mod inhibit;
#[cfg(feature = "lockdown")]
pub mod lockdown;
#[cfg(feature = "notification")]
pub mod notification;
#[cfg(feature = "print")]
pub mod print;
#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "access",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
pub mod request;
#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
pub mod runner;
#[cfg(feature = "screencast")]
pub mod screencast;
#[cfg(feature = "screenshot")]
pub mod screenshot;
#[cfg(feature = "settings")]
pub mod settings;
#[cfg(feature = "screencast")]
pub mod stream;
#[cfg(feature = "wallpaper")]
pub mod wallpaper;

use std::future::poll_fn;
use std::pin::Pin;
#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
use std::sync::Arc;

#[cfg(feature = "access")]
use xdg_desktop_portal_gigas_app::AccessService;
#[cfg(feature = "appchooser")]
use xdg_desktop_portal_gigas_app::AppChooserService;
#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_app::FileChooserService;
#[cfg(feature = "inhibit")]
use xdg_desktop_portal_gigas_app::InhibitService;
#[cfg(feature = "notification")]
use xdg_desktop_portal_gigas_app::NotificationService;
#[cfg(feature = "screenshot")]
use xdg_desktop_portal_gigas_app::ScreenshotService;
#[cfg(feature = "settings")]
use xdg_desktop_portal_gigas_app::SettingsService;
#[cfg(feature = "wallpaper")]
use xdg_desktop_portal_gigas_app::WallpaperService;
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

    #[cfg(any(
        feature = "filechooser",
        feature = "screenshot",
        feature = "appchooser",
        feature = "wallpaper",
        feature = "notification",
        feature = "access",
        feature = "settings",
        feature = "inhibit",
        feature = "email",
        feature = "account",
        feature = "print",
        feature = "background",
        feature = "dynamiclauncher",
    ))]
    let script_runner = runner::TokioScriptRunner::new(tokio::runtime::Handle::current());

    #[cfg(feature = "filechooser")]
    if settings.filechooser.enabled {
        let service = Arc::new(FileChooserService::new(
            settings.filechooser.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            filechooser::FileChooserInterface::new(service),
        );
    }

    #[cfg(feature = "screenshot")]
    if settings.screenshot.enabled {
        let service = Arc::new(ScreenshotService::new(
            settings.screenshot.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            screenshot::ScreenshotInterface::new(service),
        );
    }

    #[cfg(feature = "appchooser")]
    if settings.appchooser.enabled {
        let service = Arc::new(AppChooserService::new(
            settings.appchooser.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            appchooser::AppChooserInterface::new(service),
        );
    }

    #[cfg(feature = "wallpaper")]
    if settings.wallpaper.enabled {
        let service = Arc::new(WallpaperService::new(
            settings.wallpaper.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            wallpaper::WallpaperInterface::new(service),
        );
    }

    #[cfg(feature = "notification")]
    if settings.notification.enabled {
        let service = Arc::new(NotificationService::new(
            settings.notification.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            notification::NotificationInterface::new(service),
        );
    }

    #[cfg(feature = "access")]
    if settings.access.enabled {
        let service = Arc::new(AccessService::new(
            settings.access.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(PORTAL_OBJECT_PATH, access::AccessInterface::new(service));
    }

    #[cfg(feature = "settings")]
    if settings.settings_portal.enabled {
        let service = Arc::new(SettingsService::new(
            settings.settings_portal.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            settings::SettingsInterface::new(service),
        );
    }

    #[cfg(feature = "email")]
    if settings.email.enabled {
        use xdg_desktop_portal_gigas_app::EmailService;
        let service = Arc::new(EmailService::new(
            settings.email.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(PORTAL_OBJECT_PATH, email::EmailInterface::new(service));
    }

    #[cfg(feature = "account")]
    if settings.account.enabled {
        use xdg_desktop_portal_gigas_app::AccountService;
        let service = Arc::new(AccountService::new(
            settings.account.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(PORTAL_OBJECT_PATH, account::AccountInterface::new(service));
    }

    #[cfg(feature = "print")]
    if settings.print.enabled {
        use xdg_desktop_portal_gigas_app::PrintService;
        let service = Arc::new(PrintService::new(
            settings.print.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(PORTAL_OBJECT_PATH, print::PrintInterface::new(service));
    }

    #[cfg(feature = "background")]
    if settings.background.enabled {
        use xdg_desktop_portal_gigas_app::BackgroundService;
        let service = Arc::new(BackgroundService::new(
            settings.background.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            background::BackgroundInterface::new(service),
        );
    }

    #[cfg(feature = "dynamiclauncher")]
    if settings.dynamiclauncher.enabled {
        use xdg_desktop_portal_gigas_app::DynamicLauncherService;
        let service = Arc::new(DynamicLauncherService::new(
            settings.dynamiclauncher.clone(),
            script_runner.clone(),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            dynamiclauncher::DynamicLauncherInterface::new(service),
        );
    }

    #[cfg(feature = "lockdown")]
    if settings.lockdown.enabled {
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            lockdown::LockdownInterface::new(settings.lockdown.switches),
        );
    }

    #[cfg(any(feature = "inhibit", feature = "screencast"))]
    let active_scripts = Arc::new(active::ActiveScripts::new());

    #[cfg(feature = "screencast")]
    if settings.screencast.enabled {
        use xdg_desktop_portal_gigas_app::ScreenCastService;
        let service = Arc::new(ScreenCastService::new(
            settings.screencast.clone(),
            stream::TokioStreamRunner::new(tokio::runtime::Handle::current()),
        ));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            screencast::ScreenCastInterface::new(service, Arc::clone(&active_scripts)),
        );
    }

    #[cfg(feature = "inhibit")]
    if settings.inhibit.enabled {
        let service = Arc::new(InhibitService::new(settings.inhibit.clone(), script_runner));
        builder = builder.serve_at(
            PORTAL_OBJECT_PATH,
            inhibit::InhibitInterface::new(service, Arc::clone(&active_scripts)),
        );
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
        interfaces = ?settings.enabled_interfaces(),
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

    #[cfg(any(feature = "inhibit", feature = "screencast"))]
    active_scripts.cancel_and_wait().await;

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
