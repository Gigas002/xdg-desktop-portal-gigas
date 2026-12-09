//! `org.freedesktop.impl.portal.AppChooser` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{AppChooserService, CancelToken};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::appchooser::AppChooserRequest;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::extract::{extract_bool, extract_string};
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.AppChooser` at
/// `/org/freedesktop/portal/desktop`.
pub struct AppChooserInterface {
    service: Arc<AppChooserService<TokioScriptRunner>>,
}

impl AppChooserInterface {
    /// Creates a new AppChooser interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<AppChooserService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.AppChooser")]
impl AppChooserInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    async fn choose_application(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        choices: Vec<String>,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let mut req = AppChooserRequest {
            app_id,
            choices,
            ..AppChooserRequest::default()
        };
        for (key, val) in &options {
            match key.as_str() {
                "last_choice" => {
                    req.last_choice =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                "modal" => {
                    req.modal = extract_bool(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                "content_type" => {
                    req.content_type =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                "filename" => {
                    req.filename =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                "title" => {
                    req.title =
                        Some(extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?);
                }
                other => {
                    tracing::debug!(option = other, "ignoring unsupported AppChooser option");
                }
            }
        }

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.choose_application(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(res)) => {
                let mut map = HashMap::new();
                if res.response == PortalResponse::Success
                    && let Some(choice) = res.choice
                {
                    let val = Variant::from(choice)
                        .try_into_owned()
                        .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
                    map.insert("choice".to_string(), val);
                }
                Ok((res.response.as_u32(), map))
            }
            Ok(Err(err)) => {
                tracing::error!(error = %err, "AppChooser request failed");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "AppChooser worker task panicked");
                Ok((PortalResponse::Other.as_u32(), HashMap::new()))
            }
        }
    }

    async fn update_choices(
        &self,
        handle: OwnedObjectPath,
        choices: Vec<String>,
    ) -> zbus::fdo::Result<()> {
        tracing::debug!(
            handle = %handle,
            count = choices.len(),
            "received AppChooser.UpdateChoices (script-based chooser uses initial choices)"
        );
        Ok(())
    }
}
