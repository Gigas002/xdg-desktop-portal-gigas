//! `org.freedesktop.impl.portal.FileChooser` D-Bus interface adapter.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use xdg_desktop_portal_gigas_app::{CancelToken, FileChooserResult, FileChooserService};
use xdg_desktop_portal_gigas_core::filechooser::{
    OpenFileRequest, SaveFileRequest, SaveFilesRequest,
};
use xdg_desktop_portal_gigas_core::{PortalResponse, decode_dbus_c_bytes};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::dbus::request::RequestRegistration;
use crate::dbus::runner::TokioScriptRunner;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.FileChooser` at
/// `/org/freedesktop/portal/desktop`.
pub struct FileChooserInterface {
    service: Arc<FileChooserService<TokioScriptRunner>>,
}

impl FileChooserInterface {
    /// Creates a new D-Bus interface backed by `service`.
    #[must_use]
    pub const fn new(service: Arc<FileChooserService<TokioScriptRunner>>) -> Self {
        Self { service }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooserInterface {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }

    async fn open_file(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let req =
            parse_open_options(app_id, title, &options).map_err(zbus::fdo::Error::InvalidArgs)?;

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.open_file(&req, &cancel)).await;
        reg.unregister().await;

        map_service_outcome("OpenFile", outcome)
    }

    async fn save_file(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let req =
            parse_save_options(app_id, title, &options).map_err(zbus::fdo::Error::InvalidArgs)?;

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.save_file(&req, &cancel)).await;
        reg.unregister().await;

        map_service_outcome("SaveFile", outcome)
    }

    async fn save_files(
        &self,
        #[zbus(connection)] conn: &Connection,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
        let req = parse_save_files_options(app_id, title, &options)
            .map_err(zbus::fdo::Error::InvalidArgs)?;

        let cancel = CancelToken::new();
        let reg = RequestRegistration::register(conn, handle, cancel.clone())
            .await
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;

        let service = Arc::clone(&self.service);
        let outcome = tokio::task::spawn_blocking(move || service.save_files(&req, &cancel)).await;
        reg.unregister().await;

        map_service_outcome("SaveFiles", outcome)
    }
}

fn map_service_outcome(
    method: &str,
    joined: Result<
        Result<FileChooserResult, xdg_desktop_portal_gigas_app::AppError>,
        tokio::task::JoinError,
    >,
) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
    match joined {
        Ok(Ok(result)) => encode_portal_result(result),
        Ok(Err(err)) => {
            tracing::error!(method, error = %err, "FileChooser request failed");
            Ok((PortalResponse::Other.as_u32(), HashMap::new()))
        }
        Err(join_err) => {
            tracing::error!(method, error = %join_err, "FileChooser worker task panicked");
            Ok((PortalResponse::Other.as_u32(), HashMap::new()))
        }
    }
}

fn encode_portal_result(
    result: FileChooserResult,
) -> zbus::fdo::Result<(u32, HashMap<String, OwnedVariant>)> {
    let mut map = HashMap::new();
    if result.response == PortalResponse::Success {
        let uris_val = Variant::from(result.uris)
            .try_into_owned()
            .map_err(|err| zbus::fdo::Error::Failed(err.to_string()))?;
        map.insert("uris".to_string(), uris_val);
    }
    Ok((result.response.as_u32(), map))
}

/// Decodes `OpenFile` D-Bus `a{sv}` options into an [`OpenFileRequest`].
pub fn parse_open_options(
    app_id: String,
    title: String,
    options: &HashMap<String, OwnedVariant>,
) -> Result<OpenFileRequest, String> {
    let mut req = OpenFileRequest {
        app_id,
        title,
        ..OpenFileRequest::default()
    };

    for (key, val) in options {
        match key.as_str() {
            "multiple" => req.multiple = extract_bool(key, val)?,
            "directory" => req.directory = extract_bool(key, val)?,
            "modal" => req.modal = extract_bool(key, val)?,
            "accept_label" => req.accept_label = Some(extract_string(key, val)?),
            "current_folder" => req.current_folder = Some(extract_c_path(key, val)?),
            other => {
                tracing::debug!(option = other, "ignoring unsupported OpenFile option");
            }
        }
    }

    Ok(req)
}

/// Decodes `SaveFile` D-Bus `a{sv}` options into a [`SaveFileRequest`].
pub fn parse_save_options(
    app_id: String,
    title: String,
    options: &HashMap<String, OwnedVariant>,
) -> Result<SaveFileRequest, String> {
    let mut req = SaveFileRequest {
        app_id,
        title,
        ..SaveFileRequest::default()
    };

    for (key, val) in options {
        match key.as_str() {
            "modal" => req.modal = extract_bool(key, val)?,
            "accept_label" => req.accept_label = Some(extract_string(key, val)?),
            "current_name" => req.current_name = Some(extract_string(key, val)?),
            "current_folder" => req.current_folder = Some(extract_c_path(key, val)?),
            "current_file" => req.current_file = Some(extract_c_path(key, val)?),
            other => {
                tracing::debug!(option = other, "ignoring unsupported SaveFile option");
            }
        }
    }

    Ok(req)
}

/// Decodes `SaveFiles` D-Bus `a{sv}` options into a [`SaveFilesRequest`].
pub fn parse_save_files_options(
    app_id: String,
    title: String,
    options: &HashMap<String, OwnedVariant>,
) -> Result<SaveFilesRequest, String> {
    let mut req = SaveFilesRequest {
        app_id,
        title,
        ..SaveFilesRequest::default()
    };

    for (key, val) in options {
        match key.as_str() {
            "modal" => req.modal = extract_bool(key, val)?,
            "accept_label" => req.accept_label = Some(extract_string(key, val)?),
            "current_folder" => req.current_folder = Some(extract_c_path(key, val)?),
            "files" => req.files = extract_c_string_list(key, val)?,
            other => {
                tracing::debug!(option = other, "ignoring unsupported SaveFiles option");
            }
        }
    }

    Ok(req)
}

fn extract_bool(key: &str, val: &OwnedVariant) -> Result<bool, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    bool::try_from(cloned).map_err(|err| format!("option '{key}' expected bool: {err}"))
}

fn extract_string(key: &str, val: &OwnedVariant) -> Result<String, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    String::try_from(cloned).map_err(|err| format!("option '{key}' expected string: {err}"))
}

fn extract_c_path(key: &str, val: &OwnedVariant) -> Result<PathBuf, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    let raw = Vec::<u8>::try_from(cloned)
        .map_err(|err| format!("option '{key}' expected byte array (ay): {err}"))?;
    let trimmed = decode_dbus_c_bytes(&raw).map_err(|err| format!("option '{key}': {err}"))?;
    Ok(bytes_to_path_buf(trimmed))
}

fn extract_c_string_list(key: &str, val: &OwnedVariant) -> Result<Vec<String>, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    let raw_list = Vec::<Vec<u8>>::try_from(cloned)
        .map_err(|err| format!("option '{key}' expected array of byte arrays (aay): {err}"))?;

    let mut out = Vec::with_capacity(raw_list.len());
    for raw in raw_list {
        let trimmed = decode_dbus_c_bytes(&raw).map_err(|err| format!("option '{key}': {err}"))?;
        out.push(String::from_utf8_lossy(&trimmed).into_owned());
    }
    Ok(out)
}

#[cfg(unix)]
fn bytes_to_path_buf(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn bytes_to_path_buf(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(OsString::from(String::from_utf8_lossy(&bytes).into_owned()))
}

#[cfg(test)]
mod tests;
