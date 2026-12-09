//! `org.freedesktop.impl.portal.Notification` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::NotificationService;
use xdg_desktop_portal_gigas_core::notification::{
    AddNotificationRequest, NotificationPriority, RemoveNotificationRequest,
};
use zbus::OwnedVariant;

use crate::dbus::extract::extract_string;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Notification` at
/// `/org/freedesktop/portal/desktop`.
pub struct NotificationInterface {
    service: Arc<NotificationService<TokioScriptRunner>>,
}

impl NotificationInterface {
    /// Creates a new Notification interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<NotificationService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Notification")]
impl NotificationInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    #[zbus(property)]
    fn supported_options(&self) -> HashMap<String, OwnedVariant> {
        HashMap::new()
    }

    async fn add_notification(
        &self,
        app_id: String,
        id: String,
        notification: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<()> {
        let mut req = AddNotificationRequest {
            app_id,
            id,
            ..AddNotificationRequest::default()
        };
        for (key, val) in &notification {
            match key.as_str() {
                "title" => {
                    req.title = extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                "body" => {
                    req.body = extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                "priority" => {
                    let raw = extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                    req.priority = raw
                        .parse::<NotificationPriority>()
                        .map_err(|err| zbus::fdo::Error::InvalidArgs(err.to_string()))?;
                }
                "icon" => {
                    req.icon = extract_notification_icon(val);
                }
                "default-action" => {
                    req.default_action =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                other => {
                    tracing::debug!(option = other, "ignoring unsupported Notification field");
                }
            }
        }

        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.add_notification(&req)).await;
        match outcome {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "AddNotification failed");
                Err(zbus::fdo::Error::Failed(err.to_string()))
            }
            Err(join_err) => Err(zbus::fdo::Error::Failed(join_err.to_string())),
        }
    }

    async fn remove_notification(&self, app_id: String, id: String) -> zbus::fdo::Result<()> {
        let req = RemoveNotificationRequest { app_id, id };
        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.remove_notification(&req)).await;
        match outcome {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "RemoveNotification failed");
                Err(zbus::fdo::Error::Failed(err.to_string()))
            }
            Err(join_err) => Err(zbus::fdo::Error::Failed(join_err.to_string())),
        }
    }

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        app_id: &str,
        id: &str,
        action: &str,
        parameter: Vec<OwnedVariant>,
    ) -> zbus::Result<()>;
}

/// Extracts an icon name or path from either a plain string (`s`) or a GLib serialized `GIcon`
/// (`(sv)` such as `("themed", ["dialog-information"])` or `("file", "/path/to/icon.png")`).
fn extract_notification_icon(val: &OwnedVariant) -> Option<String> {
    if let Ok(name) = extract_string("icon", val) {
        return (!name.trim().is_empty()).then_some(name);
    }

    let zbus::Variant::Structure(structure) = &**val else {
        return None;
    };
    let fields = structure.fields();
    if fields.len() != 2 {
        return None;
    }
    let kind = match &fields[0] {
        zbus::Variant::Str(s) => s.as_str(),
        _ => return None,
    };
    let inner = match &fields[1] {
        zbus::Variant::Variant(v) => v.as_ref(),
        other => other,
    };

    match kind {
        "themed" => match inner {
            zbus::Variant::Array(arr) => arr.iter().find_map(|item| match item {
                zbus::Variant::Str(s) if !s.trim().is_empty() => Some(s.to_string()),
                _ => None,
            }),
            zbus::Variant::Str(s) if !s.trim().is_empty() => Some(s.to_string()),
            _ => None,
        },
        "file" => {
            let zbus::Variant::Str(raw) = inner else {
                return None;
            };
            if raw.trim().is_empty() {
                return None;
            }
            if let Ok(bytes) = xdg_desktop_portal_gigas_core::decode_file_uri(raw.as_str()) {
                Some(String::from_utf8_lossy(&bytes).into_owned())
            } else {
                Some(raw.to_string())
            }
        }
        _ => None,
    }
}
