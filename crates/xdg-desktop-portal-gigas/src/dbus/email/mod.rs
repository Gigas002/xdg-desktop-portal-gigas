//! `org.freedesktop.impl.portal.Email` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, EmailService};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::email::EmailRequest;
use zbus::{Connection, OwnedObjectPath, OwnedVariant};

use crate::dbus::extract::{extract_string, extract_strings};
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Email` at
/// `/org/freedesktop/portal/desktop`.
pub struct EmailInterface {
    service: Arc<EmailService<TokioScriptRunner>>,
}

impl EmailInterface {
    /// Creates a new Email interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<EmailService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

/// Reads `ComposeEmail`'s options into a request.
///
/// # Errors
///
/// A message naming the option whose type is wrong.
pub fn email_request(
    app_id: String,
    options: &HashMap<String, OwnedVariant>,
) -> Result<EmailRequest, String> {
    let mut req = EmailRequest {
        app_id,
        ..EmailRequest::default()
    };
    for (key, val) in options {
        match key.as_str() {
            "address" => req.to.insert(0, extract_string(key, val)?),
            "addresses" => req.to.extend(extract_strings(key, val)?),
            "cc" => req.cc = extract_strings(key, val)?,
            "bcc" => req.bcc = extract_strings(key, val)?,
            "subject" => req.subject = extract_string(key, val)?,
            "body" => req.body = extract_string(key, val)?,
            "attachments" => req.attachments = extract_strings(key, val)?,
            other => tracing::debug!(option = other, "ignoring unsupported Email option"),
        }
    }
    Ok(req)
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Email")]
impl EmailInterface {
    async fn compose_email(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let req = email_request(app_id, &options).map_err(zbus::fdo::Error::InvalidArgs)?;
        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.compose(&req, &cancel)).await;
        reg.unregister().await;

        let response = match outcome {
            Ok(Ok(response)) => response,
            Ok(Err(err)) => {
                tracing::error!(error = %err, "ComposeEmail failed");
                PortalResponse::Other
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "Email worker task panicked");
                PortalResponse::Other
            }
        };
        Ok((response.as_u32(), HashMap::new()))
    }
}

#[cfg(test)]
mod tests;
