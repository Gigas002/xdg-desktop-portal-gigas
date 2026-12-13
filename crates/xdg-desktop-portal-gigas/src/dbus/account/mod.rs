//! `org.freedesktop.impl.portal.Account` D-Bus interface adapter.

use std::collections::HashMap;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{AccountService, CancelToken};
use xdg_desktop_portal_gigas_core::PortalResponse;
use xdg_desktop_portal_gigas_core::account::{AccountRequest, UserInformation};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::extract::extract_string;
use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

type Results = HashMap<String, OwnedVariant>;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Account` at
/// `/org/freedesktop/portal/desktop`.
pub struct AccountInterface {
    service: Arc<AccountService<TokioScriptRunner>>,
}

impl AccountInterface {
    /// Creates a new Account interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<AccountService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

/// The `results` vardict for shared information: `id`, `name`, and `image` when set.
///
/// # Errors
///
/// A message when a value can't become a D-Bus variant.
pub fn account_results(info: UserInformation) -> Result<Results, String> {
    let owned = |v: String| Variant::from(v).try_into_owned().map_err(|e| e.to_string());
    let mut results = Results::new();
    results.insert("id".into(), owned(info.id)?);
    results.insert("name".into(), owned(info.name)?);
    if let Some(image) = info.image {
        results.insert("image".into(), owned(image)?);
    }
    Ok(results)
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Account")]
impl AccountInterface {
    async fn get_user_information(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _window: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, Results)> {
        let mut req = AccountRequest {
            app_id,
            reason: String::new(),
        };
        for (key, val) in &options {
            match key.as_str() {
                "reason" => {
                    req.reason = extract_string(key, val).map_err(zbus::fdo::Error::InvalidArgs)?;
                }
                other => tracing::debug!(option = other, "ignoring unsupported Account option"),
            }
        }
        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
        let service = Arc::clone(&self.service);
        let outcome =
            tokio::task::spawn_blocking(move || service.user_information(&req, &cancel)).await;
        reg.unregister().await;

        match outcome {
            Ok(Ok(Some(info))) => Ok((
                PortalResponse::Success.as_u32(),
                account_results(info).map_err(zbus::fdo::Error::Failed)?,
            )),
            Ok(Ok(None)) => Ok((PortalResponse::Cancelled.as_u32(), Results::new())),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "GetUserInformation failed");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
            Err(join_err) => {
                tracing::error!(error = %join_err, "Account worker task panicked");
                Ok((PortalResponse::Other.as_u32(), Results::new()))
            }
        }
    }
}

#[cfg(test)]
mod tests;
