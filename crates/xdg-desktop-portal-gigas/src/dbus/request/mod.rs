//! Per-request `org.freedesktop.impl.portal.Request` D-Bus object for `Close()` cancellation.

use xdg_desktop_portal_gigas_app::CancelToken;
use zbus::{Connection, ObjectServer, OwnedObjectPath, message::Header};

/// D-Bus object exposed at a caller's request handle path while a portal dialog is active.
pub struct RequestInterface {
    cancel: CancelToken,
}

impl RequestInterface {
    /// Creates a new request interface bound to `cancel`.
    #[must_use]
    pub const fn new(cancel: CancelToken) -> Self {
        Self { cancel }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl RequestInterface {
    async fn close(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<()> {
        tracing::info!("received Request.Close; cancelling active portal request");
        self.cancel.cancel();
        if let Some(path) = header.path() {
            let _ = server.remove::<Self, _>(path).await;
        }
        Ok(())
    }
}

/// Registers a [`RequestInterface`] at `handle` and provides cleanup once the request finishes.
pub struct RequestRegistration {
    conn: Connection,
    path: OwnedObjectPath,
}

impl RequestRegistration {
    /// Exports `org.freedesktop.impl.portal.Request` on `conn` at `path`.
    pub async fn register(
        conn: &Connection,
        path: OwnedObjectPath,
        cancel: CancelToken,
    ) -> Result<Self, zbus::Error> {
        conn.object_server()
            .at(&path, RequestInterface::new(cancel))
            .await?;
        Ok(Self {
            conn: conn.clone(),
            path,
        })
    }

    /// Removes the request object from D-Bus (no-op if `Close()` already removed it).
    pub async fn unregister(self) {
        let _ = self
            .conn
            .object_server()
            .remove::<RequestInterface, _>(&self.path)
            .await;
    }
}

#[cfg(test)]
mod tests;
